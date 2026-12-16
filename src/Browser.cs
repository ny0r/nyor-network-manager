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
        string host=Path.Combine(dir,"NYOR.Host.1.4.0.exe");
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
    bool linked;
    void SetupBrowser(Panel p){
        Caption(p,"Download activity",0,23);
        Caption(p,"Live download rates for NYOR and connected browser profiles. Video streams and other apps are excluded.",46,14);
        traffic=Caption(p,"NYOR       Idle",97,17);traffic.ForeColor=mint;
        for(int i=0;i<2;i++)browsers[i]=Caption(p,"",139+i*42,17);
        ReadBrowser();
        Caption(p,"Browser protection",235,20);
        linked=File.Exists(Local("linked"));
        protect=new CheckBox{Text="Protect gaming from browser downloads",Checked=linked&&File.Exists(Local("autoPause")),Enabled=linked};
        protect.SetBounds(28,283,735,32);p.Controls.Add(protect);
        smart=new CheckBox{Text="Smart pacing",Checked=File.Exists(Local("pacing")),Enabled=protect.Checked};
        smart.SetBounds(470,283,270,32);protect.Width=425;p.Controls.Add(smart);
        smart.CheckedChanged+=delegate{
            budget.Reset();
            try{if(smart.Checked)File.WriteAllText(Local("pacing"),"yes");else File.Delete(Local("pacing"));PublishMode();}
            catch(Exception e){Warn(e.Message);}
        };
        protect.CheckedChanged+=delegate{
            smart.Enabled=protect.Checked;budget.Reset();
            try{if(protect.Checked)File.WriteAllText(Local("autoPause"),"yes");else File.Delete(Local("autoPause"));PublishMode();}
            catch(Exception e){Warn(e.Message);}
        };
        Caption(p,"1    Register NYOR for your Windows account. Keep NYOR.exe in this folder.",327);
        Caption(p,"2    Open brave://extensions or chrome://extensions and turn on Developer mode.",358);
        Caption(p,"3    Choose Load unpacked and select the extension folder in the extracted ZIP.",389);
        ActionAt(p,"Register",26,443,140,delegate{
            try{Bridge.Register(true);File.WriteAllText(Local("linked"),"yes");linked=protect.Enabled=true;Warn("Registered. Load or reload the extension in your browser.");}catch(Exception e){Warn(e.Message);}
        });
        ActionAt(p,"Disconnect",181,443,140,delegate{
            try{protect.Checked=false;linked=protect.Enabled=false;File.Delete(Local("linked"));File.Delete(Local("protect"));Bridge.Register(false);}catch(Exception e){Warn(e.Message);}
        });
        Caption(p,"Smart uses pause and resume to approximate the game limit across browsers. Off means full pause.",484,14);
    }
    void PublishMode(){
        if(smart!=null)smart.Text="Smart pacing"+(smart.Enabled&&targetRate>0?"   /   "+targetRate+" Mbps   "+(budget.Holding?"Hold":"Flow"):"");
        if(!linked)return;
        try{
            var path=Local("protect");
            if(exiting||activeGame==null||!protect.Checked||(smart.Checked&&!budget.Holding)){if(File.Exists(path))File.Delete(path);}
            else if(File.Exists(path))File.SetLastWriteTimeUtc(path,DateTime.UtcNow);else File.WriteAllText(path,"on");
        }catch(IOException){}catch(UnauthorizedAccessException){}
    }
    void ReadBrowser(){
        browserRate=0;
        for(int i=0;i<2;i++){
            var app=i==0?"Brave":"Chrome";var path=Local(app+".rates");
            string message="Waiting for companion";
            try{if(Bridge.Fresh(path)){
                var data=File.ReadAllLines(path);
                if(Bridge.Valid(data))browserRate+=int.Parse(data[1])/1000.0;
                if(Bridge.Valid(data))message=(int.Parse(data[1])/1000.0).ToString("0.00")+" Mbps       "+data[2]+" active       "+data[3]+" paused by NYOR";
            }}catch(IOException){}catch(UnauthorizedAccessException){}
            browsers[i].Text=app+"       "+message;
        }
    }
}
