using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Windows.Forms;
using Microsoft.Win32;

static class Bridge {
    const string Origin="chrome-extension://jinfboofofhophiipomiiegdoiifbcao/";
    static string dir=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"NYOR");
    static string manifest=Path.Combine(dir,"host.json");
    static string[] keys={@"Software\Google\Chrome\NativeMessagingHosts\com.nyor.downloads",@"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.nyor.downloads"};
    public static void Register(bool enabled){
        string host=Path.Combine(dir,"NYOR.Host.1.7.0.exe");
        if(enabled&&!File.Exists(host))File.Copy(Application.ExecutablePath,host);
        if(enabled)File.WriteAllText(manifest,"{\"name\":\"com.nyor.downloads\",\"description\":\"NYOR download counters\",\"path\":\""+host.Replace("\\","\\\\")+"\",\"type\":\"stdio\",\"allowed_origins\":[\""+Origin+"\"]}");
        foreach(string name in keys)using(var k=Registry.CurrentUser.CreateSubKey(name)){
            if(enabled)k.SetValue("",manifest);
            else if((string)k.GetValue("")==manifest)k.DeleteValue("",false);
        }
    }
    public static bool Fresh(string path){return File.Exists(path)&&Math.Abs((DateTime.UtcNow-File.GetLastWriteTimeUtc(path)).TotalSeconds)<7;}
    public static bool Valid(string[] a){
        int n;return a.Length==4&&(a[0]=="Chrome"||a[0]=="Brave")&&a.Skip(1).All(t=>int.TryParse(t,out n)&&n>=0);
    }
    public static bool Run(string[] args){
        if(args.Length==0||args[0]!=Origin)return false;
        try{
            using(var input=new BinaryReader(Console.OpenStandardInput()))
            using(var output=new BinaryWriter(Console.OpenStandardOutput())){
                while(true){
                    int length=input.ReadInt32();if(length<3||length>100)break;
                    var raw=input.ReadBytes(length);if(raw.Length!=length)break;
                    var parts=Encoding.ASCII.GetString(raw,1,length-2).Split('|');
                    if(!Valid(parts))break;
                    if(!File.Exists(Path.Combine(dir,"linked")))break;
                    string state=Path.Combine(dir,"protect");
                    bool on=false;
                    try{
                        File.WriteAllLines(Path.Combine(dir,parts[0]+".rates"),parts);
                        on=Fresh(state)&&File.ReadAllText(state)=="on";
                    }catch(IOException){}
                    var msg=Encoding.ASCII.GetBytes(on?"{\"gaming\":true}":"{\"gaming\":false}");
                    output.Write(msg.Length);output.Write(msg);output.Flush();
                }
            }
        }catch(Exception){}
        return true;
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
        string state=!linked?"Setup needed":!online?"No live companion":!protect.Checked?"Monitoring only":activeGame==null?"Ready for a game":
            !smart.Checked?"Full pause requested":GuardHold?"Repeated misses • brief pause":(budget.Holding?"Hold requested":"Flow")+"    /    "+BrowserTarget+" of "+BrowserBase+" Mbps";
        limitText.Text=state;
        limitText.ForeColor=online?mint:muted;
        helpText.Text=!online?"Register once, then load the extension in Brave or Chrome. Reload it if reports stop.":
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
        linked=File.Exists(Local("linked"));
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
        ActionAt(p,"Setup help",513,443,138,delegate{
            Warn("Register once, then open brave://extensions or chrome://extensions. Enable Developer mode and load the extracted extension folder. Keep your existing extension when upgrading. Turn protection off before removing it.");
        });
        ActionAt(p,"Register",26,443,140,delegate{
            try{Bridge.Register(true);File.WriteAllText(Local("linked"),"yes");linked=protect.Enabled=true;ReadBrowser();ShowBrowser();Warn("Registered. Load or reload the extension in your browser.");}catch(Exception e){Warn(e.Message);}
        });
        ActionAt(p,"Disconnect",181,443,140,delegate{
            try{protect.Checked=false;linked=protect.Enabled=false;File.Delete(Local("linked"));File.Delete(Local("protect"));Bridge.Register(false);ReadBrowser();ShowBrowser();}catch(Exception e){Warn(e.Message);}
        });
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
