using System;
using System.IO;
using System.Drawing;
using System.Net;
using System.Windows.Forms;
using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using System.Threading.Tasks;
using System.Linq;

partial class Dashboard {
    const string Feed="https://raw.githubusercontent.com/ny0r/nyor-network-manager/main/downloads/";
    Label updateStatus;
    Button install,check;
    TextBox notes;
    ProgressBar percent;
    Version nextVersion;
    string digest;
    bool installing;
    Timer schedule=new Timer{Interval=21600000};
    static string Hash(string path){
        using(var file=File.OpenRead(path))using(var sha=SHA256.Create())return BitConverter.ToString(sha.ComputeHash(file)).Replace("-","").ToLowerInvariant();
    }
    void SetupUpdates(Panel p){
        Caption(p,"Software updates",0,23);
        updateStatus=Caption(p,"NYOR 1.7.0     •     Ready to check GitHub",50);updateStatus.ForeColor=mint;
        var auto=new CheckBox{Checked=!File.Exists(Local("manual")),Text="Check GitHub at launch and every six hours"};
        auto.SetBounds(28,94,630,31);p.Controls.Add(auto);
        auto.CheckedChanged+=delegate{
            try{if(auto.Checked)File.Delete(Local("manual"));else File.WriteAllText(Local("manual"),"yes");}catch(Exception e){Warn(e.Message);}
        };
        check=ActionAt(p,"Check now",26,144,138,delegate{CheckFeed();});
        install=ActionAt(p,"Install and reopen",178,144,186,Install);install.Enabled=false;
        percent=new ProgressBar();percent.SetBounds(28,202,p.Width-56,8);p.Controls.Add(percent);
        Caption(p,"Release notes",228,20);
        notes=new TextBox{Multiline=true,ReadOnly=true,ScrollBars=ScrollBars.Vertical,BackColor=card,ForeColor=ink,BorderStyle=BorderStyle.None,Text="1.7.0\r\n\r\nIntelligent Network Optimization Edition\r\nDashboard widgets and game automation\r\nNetwork tools, daily traffic, overlay layouts and settings search\r\nCompatible with your current companion"};
        notes.SetBounds(28,280,p.Width-56,p.Height-308);p.Controls.Add(notes);
        percent.Anchor=notes.Anchor=AnchorStyles.Top|AnchorStyles.Left|AnchorStyles.Right;
        notes.Anchor|=AnchorStyles.Bottom;
        schedule.Tick+=delegate{if(auto.Checked)CheckFeed();};
        Shown+=delegate{schedule.Start();if(auto.Checked&&Path.GetFileName(Application.ExecutablePath)=="NYOR.exe")CheckFeed();};
        FormClosed+=delegate{schedule.Dispose();};
    }
    static byte[] ReadFeed(string name,int maximum,Action<int> report){
        var req=(HttpWebRequest)WebRequest.Create(Feed+name);
        req.AllowAutoRedirect=false;req.Timeout=req.ReadWriteTimeout=15000;
        using(var response=(HttpWebResponse)req.GetResponse()){
            if(response.StatusCode!=HttpStatusCode.OK||response.ContentLength>maximum)throw new IOException("Unexpected GitHub response.");
            using(var s=response.GetResponseStream())using(var buf=new MemoryStream()){
                var block=new byte[16384];int n;
                while((n=s.Read(block,0,block.Length))>0){
                    if(buf.Length+n>maximum)throw new IOException("File too large.");
                    buf.Write(block,0,n);
                    if(report!=null)report((int)Math.Min(99,buf.Length*100/(response.ContentLength>0?response.ContentLength:maximum)));
                }
                return buf.ToArray();
            }
        }
    }
    async void CheckFeed(){
        if(!check.Enabled||exiting)return;
        check.Enabled=install.Enabled=false;updateStatus.Text="Checking GitHub…";
        try{
            var data=await Task.Run(()=>ReadFeed("release.txt",64000,null));
            if(exiting)return;
            var lines=System.Text.Encoding.UTF8.GetString(data).Replace("\r","").Split('\n');
            Version v;
            if(lines.Length<3||!Version.TryParse(lines[0],out v)||lines[1].Length!=64||!lines[1].All(Uri.IsHexDigit))throw new IOException("Invalid release metadata.");
            notes.Text=string.Join("\r\n",lines.Skip(2));
            if(v>Assembly.GetExecutingAssembly().GetName().Version){
                nextVersion=v;digest=lines[1].ToLowerInvariant();install.Enabled=true;
                updateStatus.Text="NYOR "+v+" is available";nav[4].Text="Updates  •";
                if(!On("quiet"))tray.ShowBalloonTip(5000,"NYOR",updateStatus.Text,ToolTipIcon.Info);
            }else updateStatus.Text="Up to date     •     NYOR 1.7.0";
        }catch(Exception e){if(!exiting)updateStatus.Text="Check failed. "+e.Message;}
        finally{if(!exiting)check.Enabled=true;}
    }
    async void Install(){
        if(job!=null||activeGame!=null){Warn("Finish the download and switch to Normal before updating.");return;}
        if(Path.GetFileName(Application.ExecutablePath)!="NYOR.exe"){Warn("Run the extracted NYOR.exe with its original name.");return;}
        var dir=Application.StartupPath;
        string token=Guid.NewGuid().ToString("N"),helper=Path.Combine(dir,"NYOR.Update."+token+".exe"),pending=helper+".pending";
        installing=true;check.Enabled=install.Enabled=start.Enabled=false;percent.Value=0;
        updateStatus.Text="Downloading NYOR "+nextVersion;
        try{
            if(new DriveInfo(Path.GetPathRoot(dir)).AvailableFreeSpace<40000000)throw new IOException("Free 40 MB before updating.");
            byte[] data=null;
            try{data=await Task.Run(()=>ReadFeed("NYOR.exe",16000000,n=>BeginInvoke((Action)(()=>percent.Value=n))));}
            catch(WebException){updateStatus.Text="Connection interrupted."; }
            if(data==null){
                updateStatus.Text="Connection interrupted. Retrying once…";await Task.Delay(1800);
                if(exiting)return;
                data=await Task.Run(()=>ReadFeed("NYOR.exe",16000000,n=>BeginInvoke((Action)(()=>percent.Value=n))));
            }
            using(var f=new FileStream(pending,FileMode.CreateNew))f.Write(data,0,data.Length);
            if(Hash(pending)!=digest||AssemblyName.GetAssemblyName(pending).Version!=nextVersion)throw new IOException("Version or SHA-256 mismatch.");
            if(activeGame!=null||job!=null)throw new IOException("Activity detected. Retry when idle.");
            percent.Value=100;
            File.Copy(Application.ExecutablePath,helper);
            if(Hash(helper)!=Hash(Application.ExecutablePath))throw new IOException("Installer copy verification failed.");
            Process.Start(new ProcessStartInfo(helper,"--finish-update "+Process.GetCurrentProcess().Id+" "+digest){UseShellExecute=false});
            installing=false;Quit();
        }catch(Exception e){
            installing=false;check.Enabled=install.Enabled=start.Enabled=true;updateStatus.Text="Update stopped. "+e.Message;
            try{File.Delete(pending);File.Delete(helper);}catch{}
        }
    }
    static bool FinishUpdate(string[] args){
        string self=Application.ExecutablePath;
        if(args.Length!=3||args[0]!="--finish-update")return false;
        if(!System.Text.RegularExpressions.Regex.IsMatch(Path.GetFileName(self),@"^NYOR\.Update\.[a-f0-9]{32}\.exe$"))throw new IOException("Unexpected installer path.");
        string target=Path.Combine(Application.StartupPath,"NYOR.exe"),pending=self+".pending",backup=self+".backup";
        try{using(var parent=Process.GetProcessById(int.Parse(args[1])))if(!parent.WaitForExit(20000))throw new IOException("Close NYOR and retry.");}catch(ArgumentException){}
        if(Hash(target)!=Hash(self)||Hash(pending)!=args[2]||AssemblyName.GetAssemblyName(pending).Version<=Assembly.GetExecutingAssembly().GetName().Version)throw new IOException("Update validation failed.");
        for(int i=0;;i++){
            try{File.Replace(pending,target,backup);break;}
            catch(IOException){if(i>=5||!File.Exists(pending)||File.Exists(backup))throw;System.Threading.Thread.Sleep(400);}
        }
        try{
            using(var app=Process.Start(target)){
                for(int i=0;i<40;i++){
                    if(app.WaitForExit(250))throw new IOException("Updated app closed early.");
                    app.Refresh();
                    if(i>=12&&app.MainWindowTitle.StartsWith("NYOR")&&app.MainWindowTitle.Contains("Network Manager")&&app.Responding)return true;
                }
                if(!app.HasExited){
                    MessageBox.Show("NYOR has not confirmed startup. Check the window before continuing. Previous copy saved at "+backup,"NYOR update");
                    return true;
                }
                throw new IOException("No startup window.");
            }
        }catch{
            for(int retry=0;;retry++){
                try{File.Replace(backup,target,null);break;}
                catch(IOException){if(retry>=5||!File.Exists(backup))throw;System.Threading.Thread.Sleep(400);}
            }
            Process.Start(target);
            MessageBox.Show("The update could not open. The previous version was restored.","NYOR recovery");
        }
        return true;
    }
}
