using System;
using System.IO;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Net.NetworkInformation;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.Win32;
using System.Reflection;
[assembly:AssemblyTitle("NYOR Network Manager")]
[assembly:AssemblyVersion("1.7.0.0")]
[assembly:System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.7.2")]
partial class Dashboard:Form {
    static Color mint=Color.FromArgb(103,242,201),lilac=Color.FromArgb(184,166,255),
        muted=Color.FromArgb(166,178,196),card=Color.FromArgb(17,21,28),field=Color.FromArgb(35,41,52);
    Label[] values=new Label[5],metricLabels=new Label[5];
    Label status,detected,progress;
    TextBox games,link;
    NumericUpDown cap;
    Button[] modes=new Button[3];
    Button start,pause,stop;
    Panel bar;
    NotifyIcon tray;
    CheckBox startup;
    int mode;
    Transfer job;
    string playing;
        class MonitorPanel:Panel{
        public MonitorPanel(){DoubleBuffered=true;BackColor=Color.Black;}
    }
    MonitorPanel monitor=new MonitorPanel();
    string[] targets={"","1.1.1.1","8.8.8.8"};
    string[] titles={"Router","Cloudflare","Google"};
    ProbeStats[] probes={new ProbeStats(),new ProbeStats(),new ProbeStats()};
    Stopwatch session=Stopwatch.StartNew();
    Button[] select=new Button[3];
    Button toggle;
    NumericUpDown timeout;
    CheckBox alerts;
    int selected=1;
    string lastNote="No alerts this session";
    string prefs {get{return Path.Combine(Path.GetDirectoryName(config),"monitor.txt");}}
    static Color amber=Color.FromArgb(255,200,112),red=Color.FromArgb(255,119,134);
    Color HealthColor(ProbeStats p){
        if(p.Last==-2)return muted;
        if(p.Alarm)return red;
        if(p.LiveLost>0)return amber;
        return p.Sent<10?muted:mint;
    }
    static int Probe(string host,int wait){
        if(string.IsNullOrEmpty(host))return -2;
        try{using(var p=new Ping()){
            var reply=p.Send(System.Net.IPAddress.Parse(host),wait);
            return reply.Status==IPStatus.Success?(int)reply.RoundtripTime:-1;
        }}catch{return -2;}
    }
    void UpdateHealth(int[] results){
        comparison.Add(results);var events=new List<string>();
        long now=session.ElapsedMilliseconds;
        for(int i=0;i<3;i++)if(probes[i].Add(now,results[i]))events.Add(titles[i]);
        NextSample(results);Diagnose(results);BrowserProbe(results[1]);GameSample(results[1]);
        if(events.Count>0){
            lastNote=DateTime.Now.ToString("HH:mm:ss")+"    Repeated missed replies    "+string.Join(", ",events);
            if(alerts.Checked&&!On("quiet")&&On("audio"))PlaySound();
            if(alerts.Checked&&!On("quiet"))try{tray.ShowBalloonTip(5000,"NYOR network check",lastNote,ToolTipIcon.Warning);}catch(InvalidOperationException){}
        }
        var p=probes[1];int ms=p.Last;
        values[2].Text=ms==-2?"—":ms<0?"Miss":ms+" ms";
        values[3].Text=p.Recent.Jitter<0?"—":p.Recent.Jitter.ToString("0.0")+" ms";
        values[4].Text=p.LivePercent;
        values[4].ForeColor=HealthColor(p);
        if(monitor.Visible)monitor.Invalidate(true);if(mini!=null)mini.Invalidate();if(overlay!=null)overlay.Invalidate();
    }

    List<float> down=new List<float>(),up=new List<float>();
    Timer timer=new Timer{Interval=1000};
    Stopwatch watch=Stopwatch.StartNew();
    Dictionary<string,long[]> previous=new Dictionary<string,long[]>();
    bool busy,exiting;
    const string run=@"Software\Microsoft\Windows\CurrentVersion\Run";
    string config=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"NYOR","settings.txt");
    string entry="\""+Application.ExecutablePath+"\" --tray";
    T Place<T>(T c,int x,int y,int w,int h) where T:Control{
        c.SetBounds(x,y,w,h); Controls.Add(c);c.BringToFront();return c;
    }
    static Font Face(float px,bool bold=false){return new Font("Segoe UI",px,bold?FontStyle.Bold:FontStyle.Regular,GraphicsUnit.Pixel);}
    Label TextAt(string text,int x,int y,int w,int h,Color color,float size,bool bold=false){
        return Place(new Label{Text=text,TextAlign=ContentAlignment.MiddleLeft,AutoEllipsis=true,UseMnemonic=false,BackColor=Color.Transparent,ForeColor=color,Font=Face(size,bold)},x,y,w,h);
    }
    Button Btn(string s,int x,int y,int w,Action action){
        var b=Place(new SoftButton{Text=s,FlatStyle=FlatStyle.Flat,BackColor=field,ForeColor=Color.White,Font=Face(14,true),Cursor=Cursors.Hand},x,y,w,34);
        b.FlatAppearance.BorderSize=0;b.Click+=(a,e)=>action();return b;
    }
    TextBox Box(int x,int y,int width){
        return Place(new TextBox{BackColor=field,ForeColor=Color.White,Font=Face(16),BorderStyle=BorderStyle.FixedSingle},x,y,width,30);
    }
    void Warn(string msg){MessageBox.Show(this,msg,"NYOR",MessageBoxButtons.OK,MessageBoxIcon.Information);}
    public Dashboard(bool hidden){
        Text="NYOR  •  Network Manager  1.7.0  •  Intelligent Network Optimization Edition";
        BackColor=Color.Black; ForeColor=Color.White;Font=Face(14);
        AutoScaleMode=AutoScaleMode.None;DoubleBuffered=true;
        FormBorderStyle=FormBorderStyle.Sizable;MaximizeBox=true;
        ClientSize=new Size(820,650);MinimumSize=Size;ResizeRedraw=true;StartPosition=FormStartPosition.CenterScreen;
        using(var iconStream=Assembly.GetExecutingAssembly().GetManifestResourceStream("nyor.ico"))
            Icon=new Icon(iconStream);
        TextAt("NYOR",24,13,98,42,mint,28,true);
        TextAt("Network Manager",156,17,230,37,Color.White,19,true);
        status=TextAt("",435,17,360,36,mint,15,true);status.TextAlign=ContentAlignment.MiddleRight;
        string[] names={"Download","Upload","Ping","Jitter","Loss / last 60"};
        for(int i=0;i<5;i++){
            int x=25+i*156; Color co=i==0?mint:i==1?lilac:Color.White;
            metricLabels[i]=TextAt(names[i],x,67,150,22,muted,14);
            values[i]=TextAt("—",x,90,155,36,co,22,true);
        }
        TextAt("PC traffic   /   60 seconds",25,233,350,23,muted,13);
        TextAt("Ping target   /   1.1.1.1",565,233,229,23,muted,13).TextAlign=ContentAlignment.MiddleRight;
        TextAt("Gaming mode",25,273,200,36,Color.White,20,true);
        for(int i=0;i<3;i++){
            int j=i;
            modes[i]=Btn(new[]{"Auto","Gaming","Normal"}[i],460+114*i,274,106,delegate{SetMode(j);});
        }
        detected=TextAt("",25,311,770,27,mint,14);
        TextAt("Game processes   /   separate names with commas",25,349,500,23,muted,13);
        TextAt("Limit in Mbps",566,349,121,23,muted,13);
        games=Box(25,376,527);games.Text="dnplayer, LDPlayer, Ld9BoxHeadless, LdVBoxHeadless";
        cap=Place(new NumericUpDown{Minimum=1,Maximum=1000,Value=20,Font=Face(16),BackColor=field,ForeColor=Color.White},566,376,106,30);
        Btn("Save",686,371,108,SavePrefs);
        try{
            if(File.Exists(config)){
                var lines=File.ReadAllLines(config);
                int n;if(lines.Length>=2 && int.TryParse(lines[1],out n) && n>=1 && n<=1000){
                    games.Text=lines[0];cap.Value=n;
                }
            }
        }catch(Exception ex){Warn(ex.Message);}
        cap.ValueChanged+=(a,e)=>ApplyMode();
        games.TextChanged+=(a,e)=>Scan();
        TextAt("Managed download",25,428,320,35,Color.White,20,true);
        TextAt("The Mbps limit applies to NYOR downloads. Paste a direct HTTPS link.",25,464,770,25,muted,14);
        link=Box(25,497,522);
        start=Btn("Save as…",557,492,89,Download);
        start.BackColor=mint;start.ForeColor=Color.Black;
        pause=Btn("Pause",652,492,83,delegate{if(job!=null){job.Paused=!job.Paused;pause.Text=job.Paused?"Resume":"Pause";}});
        stop=Btn("Stop",741,492,55,delegate{if(job!=null)job.Stop();});
        pause.Enabled=stop.Enabled=false;
        progress=TextAt("Ready for a file",25,534,768,25,Color.White,14);
        bar=Place(new Panel{BackColor=mint},25,566,0,5);
        startup=Place(new CheckBox{Text="Start in tray at sign-in",BackColor=Color.Black,ForeColor=muted,FlatStyle=FlatStyle.Flat},25,602,220,30);
        try{using(var key=Registry.CurrentUser.OpenSubKey(run))startup.Checked=key!=null && (string)key.GetValue("NYOR")==entry;}
        catch{startup.Enabled=false;}
        startup.Click+=delegate{
            try{using(var key=Registry.CurrentUser.CreateSubKey(run)){
                if(startup.Checked)key.SetValue("NYOR",entry);
                else if((string)key.GetValue("NYOR")==entry)key.DeleteValue("NYOR",false);
            }}catch(Exception ex){startup.Checked=!startup.Checked;Warn(ex.Message);}
        };
        
        hideBtn=Btn("Hide",586,601,98,Hide);exitBtn=Btn("Exit",695,601,99,Quit);
        var menu=new ContextMenuStrip();
        menu.Items.Add("Open NYOR",null,delegate{Reveal();});
        for(int i=0;i<3;i++){int j=i;menu.Items.Add(modes[i].Text,null,delegate{SetMode(j);});}
        menu.Items.Add("Exit",null,delegate{Quit();});
        tray=new NotifyIcon{Icon=Icon,Text="NYOR",ContextMenuStrip=menu,Visible=true};
        tray.DoubleClick+=delegate{Reveal();};
        FormClosing+=(o,e)=>{
            if(installing&&e.CloseReason==CloseReason.UserClosing){e.Cancel=true;return;}
            if(!restoring && !exiting && e.CloseReason==CloseReason.UserClosing){e.Cancel=true;Hide();return;}
            exiting=true;StopStudio();timer.Stop();if(mini!=null)mini.Close();tips.Dispose();if(job!=null)job.Stop();tray.Visible=false;tray.Dispose();
        };
        Shown+=delegate{Dark(this);if(hidden)Hide();};
        ClientSize=new Size(970,650);MinimumSize=Size;
        foreach(Control item in Controls)if(item.Top>=60 && item.Top<590)item.Left+=150;
        Resize+=delegate{if(WindowState==FormWindowState.Minimized)Hide();else Arrange();};
        foreach(Control c in Controls){
            if(c==hideBtn||c==exitBtn||c==status||c==startup)continue;
            if(c.Top<60)continue;
            if(c==games||c==link||c==progress||c==detected)c.Anchor=AnchorStyles.Left|AnchorStyles.Right|AnchorStyles.Top;
            else if(c.Left>590 && c.Top>150)c.Anchor=AnchorStyles.Right|AnchorStyles.Top;
        }
        ClientSize=new Size(1110,690);
        SetupMonitor();SetupStudio();SetMode(0);timer.Tick+=delegate{Tick();};timer.Start();
    }
    void Reveal(){if(mini!=null){mini.Close();return;}WindowState=FormWindowState.Normal;Show();Activate();}
    void Quit(){
        if(installing)return;
        if(job!=null){
            if(MessageBox.Show("Cancel the current download and exit?","NYOR",MessageBoxButtons.YesNo)!=DialogResult.Yes)return;
            exiting=true;job.Stop();return;
        }
        exiting=true;Close();
    }
    void SavePrefs(){
        try{
            Directory.CreateDirectory(Path.GetDirectoryName(config));
            SafeWrite(config,new[]{games.Text,cap.Value.ToString()});Scan();
            Warn("Saved on this PC. NYOR starts in Auto mode.");
        }catch(Exception ex){Warn(ex.Message);}
    }
    void SetMode(int m){
        mode=m;
        for(int i=0;i<3;i++){modes[i].BackColor=i==mode?mint:field;modes[i].ForeColor=i==mode?Color.Black:Color.White;}
        Scan();
    }
    long scanDue;
    static List<string> Processes(){
        var names=new List<string>();
        try{foreach(var p in Process.GetProcesses())using(p){try{names.Add(p.ProcessName);}catch{}}}
        catch{return null;}
        return names;
    }
    void Scan(){MatchProcesses(Processes());}
    void MatchProcesses(List<string> names){
        if(names==null){playing=null;ApplyMode();detected.Text="Process scan unavailable. Select Gaming manually.";return;}
        running=names;playing=Mode.Match(string.Join(",",profiles.Keys),names)??Mode.Match(games.Text,names);ApplyMode();
    }
    void ApplyMode(){
        int custom;
        int rate=Mode.Limit(mode,playing,playing!=null&&profiles.TryGetValue(playing,out custom)?custom:(int)cap.Value);
        if(mode==0&&rate==0&&Scheduled)rate=Get("scheduleRate",20);
        TrackGame(rate);
        if(job!=null)job.Rate=rate;
        string state=rate>0?"GAMING   /   "+rate+" Mbps limit":"NORMAL   /   No limit";
        if(status.Text!=state){status.Text=state;tray.Text="NYOR   "+state;}
        int instances=running.Count(n=>string.Equals(n,"dnplayer",StringComparison.OrdinalIgnoreCase));
        int engines=running.Count(n=>n.Equals("Ld9BoxHeadless",StringComparison.OrdinalIgnoreCase)||n.Equals("LdVBoxHeadless",StringComparison.OrdinalIgnoreCase));
        detected.Text=(mode==0?"Auto   •   ":"Manual   •   ")+(playing==null?"No matching game running":"Detected "+playing)+(instances+engines>0?"    /    LDPlayer processes "+instances+"    Engines "+engines:"");
    }
    void Measure(){
        long rx=0,tx=0;int count=0;
        double elapsed=watch.Elapsed.TotalSeconds;watch.Restart();
        var current=new Dictionary<string,long[]>();
        foreach(var nic in NetworkInterface.GetAllNetworkInterfaces()){
            if(nic.OperationalStatus!=OperationalStatus.Up || (nic.NetworkInterfaceType!=NetworkInterfaceType.Ethernet && nic.NetworkInterfaceType!=NetworkInterfaceType.Wireless80211))continue;
            try{
                var s=nic.GetIPv4Statistics();long[] before;
                long[] now={s.BytesReceived,s.BytesSent};current[nic.Id]=now;
                if(previous.TryGetValue(nic.Id,out before)){
                    rx+=Math.Max(0,now[0]-before[0]);tx+=Math.Max(0,now[1]-before[1]);count++;
                }
            }catch(NetworkInformationException){}
        }
        previous=current;CountTraffic(rx,tx);if(activeGame!=null){gameRx+=rx;gameTx+=tx;}
        for(int i=0;i<2;i++){
            var data=i==0?down:up;
            float rate=(float)((i==0?rx:tx)*8.0/1e6/Math.Max(.01,elapsed));
            values[i].Text=count==0?"—":rate.ToString("0.0")+" Mbps";
            data.Add(rate);if(data.Count>60)data.RemoveAt(0);
        }
        if(Visible && this.current==1)Invalidate(new Rectangle(20,132,ClientSize.Width-40,99));
    }

    async void Tick(){
        if(busy||exiting)return;
        busy=true;
        try{
            if(session.ElapsedMilliseconds>=scanDue){
                var names=await Task.Run(()=>Processes());
                if(exiting||IsDisposed)return;
                MatchProcesses(names);scanDue=session.ElapsedMilliseconds+(mode==2&&!Visible?8000:2000);
            }
            RefreshStudio();
            try{Measure();}catch{values[0].Text=values[1].Text="—";}
            if(job!=null){
                long bytes=System.Threading.Interlocked.Read(ref job.Bytes),total=System.Threading.Interlocked.Read(ref job.Total);
                progress.Text=(job.Paused?"Paused":"Downloading")+"    "+(bytes/1e6).ToString("0.0")+" MB"+(total>0?"  /  "+(total/1e6).ToString("0.0")+" MB":"");
                bar.Width=total>0?(int)Math.Min(ClientSize.Width-200,(ClientSize.Width-200.0)*bytes/total):0;
            }
            if(string.IsNullOrEmpty(targets[0]) && session.ElapsedMilliseconds>=10000 && session.Elapsed.Seconds%10==0)targets[0]=Gateway();
            int wait=(int)timeout.Value;
            var results=await Task.WhenAll(targets.Select(host=>Task.Run(()=>Probe(host,wait))));
            if(!exiting)UpdateHealth(results);
        }finally{busy=false;}
    }
    protected override void OnPaint(PaintEventArgs e){
        base.OnPaint(e);var g=e.Graphics;
        int w=ClientSize.Width-150;g.TranslateTransform(150,0);
        if(current!=1)return;
        Tile(g,new Rectangle(25,133,w-50,96),card,line);
        using(var pen=new Pen(field)){
            foreach(int y in new[]{157,181,205,264,417,588})g.DrawLine(pen,25,y,w-25,y);
            g.DrawLine(pen,25,568,w-25,568);
        }
        float peak=Math.Max(1,down.Concat(up).DefaultIfEmpty(1).Max());
        g.SmoothingMode=System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
        foreach(var data in new[]{down,up})using(var pen=new Pen(data==down?mint:lilac,2)){
            for(int i=1;i<data.Count;i++){
                float step=(w-60)/59f;float x=w-30-(data.Count-1-i)*step;
                g.DrawLine(pen,x-step,226-data[i-1]/peak*89,x,226-data[i]/peak*89);
            }
        }
    }
    async void Download(){
        Uri uri;
        if(!Uri.TryCreate(link.Text.Trim(),UriKind.Absolute,out uri)||!Transfer.Valid(uri)){Warn("Paste a direct https:// file URL.");return;}
        using(var dlg=new SaveFileDialog{Title="Save a new file",FileName="download.bin",Filter="All files|*.*"}){
            string name=Path.GetFileName(uri.AbsolutePath);
            if(name.Length>0 && name.Length<160 && name.IndexOfAny(Path.GetInvalidFileNameChars())<0)dlg.FileName=name;
            if(dlg.ShowDialog()!=DialogResult.OK)return;
            string dest=dlg.FileName;
            if(File.Exists(dest)){Warn("Choose a new file name. Existing files are preserved.");return;}
            var t=new Transfer();previousBytes=0;job=t;ApplyMode();
            link.Enabled=start.Enabled=false;pause.Enabled=stop.Enabled=true;bar.Width=0;
            progress.Text="Connecting…";
            try{
                await Task.Run(()=>t.Fetch(uri,dest));
                bar.Width=ClientSize.Width-200;progress.Text="Saved    "+Path.GetFileName(dest);link.Clear();
            }catch(Exception ex){progress.Text=t.Cancel?"Cancelled":"Stopped    "+ex.Message;bar.Width=0;}
            finally{
                job=null;link.Enabled=start.Enabled=true;pause.Enabled=stop.Enabled=false;pause.Text="Pause";
                if(exiting)Close();
            }
        }
    }
    static void StartupError(Exception e){
        string detail=e.GetType().Name+" — "+e.Message;
        try{
            string dir=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"NYOR");
            Directory.CreateDirectory(dir);
            File.WriteAllText(Path.Combine(dir,"startup.log"),DateTime.Now.ToString("s")+"   NYOR 1.7.0\r\n"+e.ToString());
            detail+="\r\n\r\nDetails saved in %LOCALAPPDATA%\\NYOR\\startup.log";
        }catch{}
        MessageBox.Show(detail,"NYOR 1.7.0 could not start",MessageBoxButtons.OK,MessageBoxIcon.Error);
    }
    [STAThread] static void Main(string[] args){
        if(Bridge.Run(args))return;
        try{if(!FinishUpdate(args))Launch(args);}catch(Exception ex){StartupError(ex);Environment.ExitCode=1;}
    }
    static void Launch(string[] args){
        bool first;
        using(var mutex=new System.Threading.Mutex(true,"Local\\NYOR.NetworkManager.1",out first)){
            bool windows=Environment.OSVersion.Platform==PlatformID.Win32NT;
            const string signal="Local\\NYOR.NetworkManager.Show";
            if(!first){
                if(args.Contains("--tray"))return;
                if(windows)try{
                    using(var ev=System.Threading.EventWaitHandle.OpenExisting(signal)){ev.Set();return;}
                }catch(System.Threading.WaitHandleCannotBeOpenedException){}
                MessageBox.Show("An earlier NYOR is running. Right-click its tray icon and choose Exit before opening 1.7.0.","NYOR");return;
            }
            Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
            System.Net.ServicePointManager.SecurityProtocol=System.Net.SecurityProtocolType.Tls12;
            using(var ev=windows?new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.AutoReset,signal):null)
            using(var dashboard=new Dashboard(args.Contains("--tray")))
            using(var wake=new Timer{Interval=500}){
                if(ev!=null){
                    wake.Tick+=delegate{if(!dashboard.exiting && ev.WaitOne(0))dashboard.Reveal();};
                    wake.Start();
                }
                Application.Run(dashboard);
            }
        }
    }
}
