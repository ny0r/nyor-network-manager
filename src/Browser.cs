using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Windows.Forms;
using Microsoft.Win32;

static class Bridge {
    internal const string Origin="chrome-extension://jinfboofofhophiipomiiegdoiifbcao/";
    public static bool Fresh(string path){return File.Exists(path)&&Math.Abs((DateTime.UtcNow-File.GetLastWriteTimeUtc(path)).TotalSeconds)<7;}
    public static bool Valid(string[] a){
        int n;return a.Length==4&&(a[0]=="Chrome"||a[0]=="Brave")&&a.Skip(1).All(t=>int.TryParse(t,out n)&&n>=0);
    }
}
partial class Dashboard {
    Label[] browsers=new Label[2];
    CheckBox protect,smart;
    BrowserBudget budget=new BrowserBudget();
    int targetRate;
    long lastBudget;
    double browserRate;
    bool linked,online,downloading,pausedByUs;
    readonly PingPacing pacing=new PingPacing();
    CheckBox adapt;
    Label comparisonText,limitText,helpText;
    int BrowserBase {get{return targetRate>0&&RuleRate>0?RuleRate:targetRate;}}
    int BrowserTarget {get{return adapt.Checked&&smart.Checked&&protect.Checked?pacing.Target(BrowserBase):BrowserBase;}}
    void ResetPacing(){
        guard.Reset();budget.Reset();pacing.Release();lastBudget=session.ElapsedMilliseconds;
    }
    void BrowserProbe(int ms){
        if(!online)return;
        pacing.Threshold=Sensitivity;
        pacing.Observe(ms,downloading,pausedByUs,activeGame!=null&&protect.Checked&&smart.Checked&&adapt.Checked);
        ShowBrowser();
    }
    void ShowBrowser(){
        if(comparisonText==null||current!=3||!Visible)return;
        string idle=pacing.IdleCount==0?"—":pacing.Idle+" ms ("+pacing.IdleCount+")";
        string load=pacing.BusyCount==0?"—":pacing.Busy+" ms ("+pacing.BusyCount+")";
        comparisonText.Text=online?"Cloudflare median      Idle   "+idle+"       Downloading   "+load+"       "+
            (pacing.IdleCount>=10&&pacing.BusyCount>=3?(pacing.Busy-pacing.Idle).ToString("+0;-0;0")+" ms":"Sampling…"):
            "Waiting for a browser report before comparing latency";
        string state=!linked?"Security hold":!online?"No live companion":!protect.Checked?"Monitoring only":activeGame==null?"Ready for a game":
            !smart.Checked?"Full pause requested":GuardHold?"Repeated misses • brief pause":(budget.Holding?"Hold requested":"Flow")+"    /    "+BrowserTarget+" of "+BrowserBase+" Mbps";
        limitText.Text=state;
        limitText.ForeColor=online?mint:muted;
        helpText.Text=!online?"Leave the companion disabled until review is complete.":
            !protect.Checked?"Enable protection to control downloads when Gaming starts.":
            !smart.Checked?"Full pause during Gaming. Normal resumes files paused by NYOR.":
            !adapt.Checked?"Smart pacing uses short pauses to aim for your game profile’s average rate.":
            pacing.IdleCount<10?"Collecting baseline. Leave browser downloads idle for 10 successful pings.":
            "Three replies "+pacing.Threshold+" ms above idle lower the target. Eight steady replies raise it again.";
    }
    void SetupBrowser(Panel p){
        Caption(p,"Download activity",0,23);
        Caption(p,"Managed files and browser downloads     /     Excludes video streams and other apps",40,14);
        traffic=Caption(p,"NYOR       Idle",80,16);traffic.ForeColor=mint;
        for(int i=0;i<2;i++)browsers[i]=Caption(p,"",116+i*35,16);
        comparisonText=Caption(p,"",200,15);comparisonText.ForeColor=ink;
        Caption(p,"Browser protection",256,20);
        limitText=Caption(p,"",300,17);
        linked=false;
        protect=new CheckBox{Text="Protect during Gaming",Checked=linked&&File.Exists(Local("autoPause")),Enabled=linked};
        protect.SetBounds(28,345,220,32);p.Controls.Add(protect);
        smart=new CheckBox{Text="Smart pacing",Checked=File.Exists(Local("pacing")),Enabled=protect.Checked};
        smart.SetBounds(255,345,175,32);p.Controls.Add(smart);
        adapt=new CheckBox{Text="Adjust target with ping",Checked=File.Exists(Local("adaptive")),Enabled=smart.Enabled&&smart.Checked};
        adapt.SetBounds(440,345,310,32);p.Controls.Add(adapt);
        helpText=Caption(p,"",385,14);
        ReadBrowser();ShowBrowser();
        adapt.CheckedChanged+=delegate{
            ResetPacing();
            try{if(adapt.Checked)File.WriteAllText(Local("adaptive"),"yes");else File.Delete(Local("adaptive"));PublishMode();}
            catch(Exception e){Warn(e.Message);}
        };
        smart.CheckedChanged+=delegate{
            adapt.Enabled=smart.Enabled&&smart.Checked;ResetPacing();
            try{if(smart.Checked)File.WriteAllText(Local("pacing"),"yes");else File.Delete(Local("pacing"));PublishMode();}
            catch(Exception e){Warn(e.Message);}
        };
        protect.CheckedChanged+=delegate{
            smart.Enabled=protect.Checked;adapt.Enabled=smart.Enabled&&smart.Checked;ResetPacing();
            try{if(protect.Checked)File.WriteAllText(Local("autoPause"),"yes");else File.Delete(Local("autoPause"));PublishMode();}
            catch(Exception e){Warn(e.Message);}
        };
        ActionAt(p,"Reset samples",338,443,160,delegate{pacing.Clear();ResetPacing();PublishMode();});
        Caption(p,"Browser integration suspended during the security review.",443,14);
        Caption(p,"Counts in parentheses show successful probes per group, up to 60. Use resumable downloads for pacing.",484,14);
    }
    void PublishMode(){
        ShowBrowser();
        if(!linked)return;
        try{
            var path=Local("protect");
            if(exiting||activeGame==null||!protect.Checked||(smart.Checked&&!budget.Holding&&!GuardHold)){if(File.Exists(path))File.Delete(path);}
            else if(File.Exists(path))File.SetLastWriteTimeUtc(path,DateTime.UtcNow);else File.WriteAllText(path,"on");
        }catch(IOException){}catch(UnauthorizedAccessException){}
    }
    void ReadBrowser(){
        bool wasOnline=online;
        online=downloading=pausedByUs=false;
        browserRate=0;appRates[1]=appRates[2]=0;
        for(int i=0;i<2;i++){
            var app=i==0?"Brave":"Chrome";var path=Local(app+".rates");
            string message="Waiting for companion";bool fresh=false;
            try{
                if(linked&&Bridge.Fresh(path)){
                    var data=File.ReadAllLines(path);
                    if(Bridge.Valid(data)&&data[0]==app){
                        int age=(int)Math.Abs((DateTime.UtcNow-File.GetLastWriteTimeUtc(path)).TotalSeconds);
                        double speed=int.Parse(data[1])/1000.0;
                        fresh=true;
                        if(age<4){
                            online=true;appRates[i+1]=speed;browserRate+=speed;
                            downloading|=int.Parse(data[2])>0&&speed>0;
                            pausedByUs|=int.Parse(data[3])>0||int.Parse(data[2])>0&&speed==0;
                        }
                        message=age>=4?"Delayed    /    "+age+" s since last report":
                            "Connected    •    "+age+" s ago       "+speed.ToString("0.00")+" Mbps       "+data[2]+" active       "+data[3]+" paused by NYOR";
                    }
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            browsers[i].Text=app+"       "+message;browsers[i].ForeColor=fresh?ink:muted;
        }
        if(!online&&wasOnline){pacing.Clear();ResetPacing();}
    }
}
