using System;
using System.IO;
using System.Linq;
using System.Drawing;
using System.Windows.Forms;
using System.Diagnostics;
using System.Collections.Generic;

partial class Dashboard {
    Panel[] extra=new Panel[4];
    Button[] nav=new Button[6];
    int current;
    Timer motion=new Timer{Interval=16};
    float reveal=1;
    List<string> running=new List<string>();
    SortedDictionary<string,int> profiles=new SortedDictionary<string,int>(StringComparer.OrdinalIgnoreCase);
    Stopwatch gameClock=new Stopwatch();
    string activeGame;
    int attempts,misses;
    long latency;
    Label stats,traffic;
    string Local(string file){return Path.Combine(Path.GetDirectoryName(config),file);}
    void Animate(){if(!Visible||!monitor.Visible)return;reveal=0;motion.Start();}
    void NavStyle(){for(int i=0;i<nav.Length;i++)if(nav[i]!=null)Style(nav[i],current==i);}
    void Page(int i){
        current=i;
        monitor.Visible=i==0;
        if(i==0)monitor.BringToFront();
        for(int j=0;j<extra.Length;j++){
            extra[j].Visible=i==j+2;
            if(extra[j].Visible)extra[j].BringToFront();
        }
        NavStyle();Invalidate(true);
    }
    Label Caption(Panel p,string text,int y,int size=15){
        var l=TextAt(text,26,y,p.Width-52,size>18?40:30,size>18?ink:muted,size,size>18);
        p.Controls.Add(l);l.Anchor=AnchorStyles.Left|AnchorStyles.Right|AnchorStyles.Top;return l;
    }
    Button ActionAt(Panel p,string title,int x,int y,int w,Action a){
        var b=Btn(title,x,y,w,a);p.Controls.Add(b);return b;
    }
    void SetupStudio(){
        motion.Tick+=delegate{reveal=Math.Min(1,reveal+.13f);monitor.Invalidate();if(reveal>=1)motion.Stop();};
        string[] names={"Overview","Gaming and files","Profiles","Bandwidth","Updates","History"};
        for(int i=0;i<6;i++){
            int n=i;nav[i]=i==1?toggle:Btn(names[i],14,84+i*43,133,delegate{Page(n);});
            if(i<2)continue;
            var p=extra[i-2]=new MonitorPanel{Bounds=monitor.Bounds,Visible=false};
            Controls.Add(p);
        }
        TextAt("WORKSPACE",19,55,124,23,muted,12,true);
        TextAt("DISPLAY",19,337,124,23,muted,12,true);
        TextAt("v1.5.0",19,503,120,24,muted,13);
        try{
            Directory.CreateDirectory(Path.GetDirectoryName(config));
            if(File.Exists(Local("view.txt"))){
                var a=File.ReadAllLines(Local("view.txt"));int t;
                if(a.Length==2){
                    if(int.TryParse(a[0],out t)&&t>=0&&t<3)SelectTarget(t);
                    if(int.TryParse(a[1],out t)&&t>=0&&t<3)ChangeGraph(t);
                }
            }
            if(File.Exists(Local("profiles.txt")))foreach(var lineText in File.ReadAllLines(Local("profiles.txt"))){
                var a=lineText.Split('|');int limit;
                if(a.Length==2&&a[0].Length>0&&int.TryParse(a[1],out limit)&&limit>0&&limit<=1000)profiles[a[0]]=limit;
            }
        }catch(Exception e){Warn(e.Message);}
        SetupProfiles(extra[0]);SetupBrowser(extra[1]);SetupUpdates(extra[2]);SetupHistory(extra[3]);Btn("Overlay",14,368,133,ToggleOverlay);Page(0);
    }
    void SetupProfiles(Panel p){
        Caption(p,"Gaming profiles",0,23);
        Caption(p,"Pick a running process or type its name. Profiles activate in Auto and override the default NYOR limit.",47);
        Caption(p,"Application                                                 Limit in Mbps",91);
        var pick=new ComboBox{BackColor=field,ForeColor=ink,FlatStyle=FlatStyle.Flat};
        pick.SetBounds(28,126,298,30);p.Controls.Add(pick);
        pick.DropDown+=delegate{pick.Items.Clear();pick.Items.AddRange(running.Distinct().OrderBy(n=>n).ToArray());};
        var limit=new NumericUpDown{BackColor=field,ForeColor=ink,Minimum=1,Maximum=1000,Value=cap.Value};
        limit.SetBounds(343,126,112,30);p.Controls.Add(limit);
        var list=new ListBox{BackColor=card,ForeColor=ink,BorderStyle=BorderStyle.None,Font=Face(16),IntegralHeight=false};
        list.SetBounds(28,182,p.Width-55,162);p.Controls.Add(list);list.Anchor=AnchorStyles.Left|AnchorStyles.Right|AnchorStyles.Top;
        Action refresh=delegate{list.Items.Clear();foreach(var pair in profiles)list.Items.Add(pair.Key+"      /      "+pair.Value+" Mbps");};
        refresh();
        list.SelectedIndexChanged+=delegate{if(list.SelectedIndex>=0){var key=profiles.Keys.ElementAt(list.SelectedIndex);pick.Text=key;limit.Value=profiles[key];}};
        Action save=delegate{
            refresh();Scan();
            try{File.WriteAllLines(Local("profiles.txt"),profiles.Select(k=>k.Key+"|"+k.Value));}
            catch(Exception ex){Warn(ex.Message);}
        };
        ActionAt(p,"Save profile",479,120,135,delegate{
            string key=Mode.Clean(pick.Text);
            if(key.Length<1||key.Length>100||key.IndexOfAny("|,;\\/\r\n".ToCharArray())>=0){Warn("Enter one process name.");return;}
            profiles[key]= (int)limit.Value;save();
        });
        ActionAt(p,"Remove",626,120,110,delegate{if(profiles.Remove(Mode.Clean(pick.Text)))save();});
        Caption(p,"If multiple profiles match, the first alphabetically wins. Remove the default game trigger separately.",350,14);
        Caption(p,"Current or last session",394,20);
        stats=Caption(p,"Waiting for a game",440);stats.ForeColor=mint;
        Caption(p,"Latency and missed replies use Cloudflare probes. Game servers may differ.",476,14);
    }
    void TrackGame(int rate){
        if(rate!=targetRate){ResetPacing();targetRate=rate;}
        string next=rate>0?(playing??"Manual"):null;
        if(next==activeGame)return;
        gameClock.Stop();ShowStats();Archive();activeGame=next;ResetPacing();
        if(next!=null){began=DateTime.Now;peak=spikes=0;gameClock.Restart();attempts=misses=0;latency=0;ShowStats();}
        PublishMode();
    }
    void GameSample(int ms){
        if(activeGame==null)return;
        if(probes[1].Spike)spikes++;peak=Math.Max(peak,ms);
        if(ms!=-2){attempts++;if(ms<0)misses++;else latency+=ms;}
        ShowStats();
    }
    void ShowStats(){
        if(activeGame==null||stats==null)return;
        stats.Text=activeGame+"     "+gameClock.Elapsed.ToString(@"hh\:mm\:ss")+"     Average "+(attempts>misses?(latency/(attempts-misses))+" ms":"—")+"      Missed "+misses+" / "+attempts;
    }
    long previousBytes;
    Stopwatch meter=Stopwatch.StartNew();
    void RefreshStudio(){
        long bytes=job==null?0:System.Threading.Interlocked.Read(ref job.Bytes);
        double speed=Math.Max(0,bytes-previousBytes)*8/1e6/Math.Max(.01,meter.Elapsed.TotalSeconds);
        previousBytes=bytes;meter.Restart();
        traffic.Text="NYOR       "+speed.ToString("0.00")+" Mbps       "+(job==null?"Idle":job.Paused?"Paused":"Downloading");
        ReadBrowser();
        if(online&&smart.Checked&&protect.Checked&&activeGame!=null&&(downloading||pausedByUs))budget.Step(browserRate,BrowserTarget,(session.ElapsedMilliseconds-lastBudget)/1000.0);
        else budget.Reset();
        lastBudget=session.ElapsedMilliseconds;
        PublishMode();
    }
    void StopStudio(){
        if(overlay!=null)overlay.Close();Archive();motion.Dispose();PublishMode();
        try{File.WriteAllLines(Local("view.txt"),new[]{selected.ToString(),graph.ToString()});}catch{}
    }
}

partial class Dashboard {
    ListBox history;
    int peak,spikes;
    DateTime began;
    MiniForm overlay;
    void SetupHistory(Panel p){
        Caption(p,"Gaming history",0,23);
        Caption(p,"Last 100 completed sessions on this PC     /     Cloudflare probes",45);
        Caption(p,"Started                  Duration       Avg       Peak      Spikes     Misses          Game",100,16);
        history=new ListBox{BackColor=card,ForeColor=ink,BorderStyle=BorderStyle.None,Font=new Font("Consolas",14,GraphicsUnit.Pixel),HorizontalScrollbar=true,IntegralHeight=false};
        history.SetBounds(26,137,p.Width-52,p.Height-210);p.Controls.Add(history);
        history.Anchor=AnchorStyles.Left|AnchorStyles.Top|AnchorStyles.Right|AnchorStyles.Bottom;
        try{if(File.Exists(Local("sessions.txt")))history.Items.AddRange(File.ReadAllLines(Local("sessions.txt")).Take(100).ToArray());}
        catch(Exception ex){Warn(ex.Message);}
        var clear=ActionAt(p,"Clear history",26,p.Height-52,146,delegate{
            if(MessageBox.Show(this,"Delete the saved gaming sessions?","NYOR",MessageBoxButtons.YesNo)!=DialogResult.Yes)return;
            try{File.Delete(Local("sessions.txt"));history.Items.Clear();}catch(Exception e){Warn(e.Message);}
        });
        clear.Anchor=AnchorStyles.Bottom|AnchorStyles.Left;
    }
    void Archive(){
        if(activeGame==null||history==null||gameClock.Elapsed.TotalSeconds<1)return;
        string row=string.Format("{0:yyyy-MM-dd HH:mm}   {1}   {2,5} ms   {3,5} ms   {4,4}   {5,10}    {6}",
            began,gameClock.Elapsed.ToString(@"hh\:mm\:ss"),attempts>misses?(latency/(attempts-misses)).ToString():"—",
            attempts>misses?peak.ToString():"—",spikes,misses+"/"+attempts,activeGame);
        history.Items.Insert(0,row);
        if(history.Items.Count>100)history.Items.RemoveAt(100);
        try{
            var file=Local("sessions.txt");File.WriteAllLines(file+".tmp",history.Items.Cast<string>());
            if(File.Exists(file))File.Replace(file+".tmp",file,null);else File.Move(file+".tmp",file);
        }catch(Exception e){lastNote="History save failed. "+e.Message;}
    }
    void ToggleOverlay(){
        if(overlay!=null){overlay.Close();return;}
        var bounds=Screen.FromControl(this).WorkingArea;
        var f=new MiniForm{TopMost=true,ShowInTaskbar=false,FormBorderStyle=FormBorderStyle.None,StartPosition=FormStartPosition.Manual,
            Location=new Point(bounds.Right-337,bounds.Top+20),ClientSize=new Size(314,68),BackColor=Color.Black,Opacity=.91};
        overlay=f;
        Point grab=Point.Empty;
        f.MouseDown+=(o,e)=>{grab=e.Location;if(e.Button==MouseButtons.Right)f.Close();};
        f.MouseMove+=(o,e)=>{if(e.Button==MouseButtons.Left)f.Location=new Point(f.Left+e.X-grab.X,f.Top+e.Y-grab.Y);};
        f.DoubleClick+=delegate{f.Close();};
        f.FormClosed+=delegate{overlay=null;};
        f.Paint+=(o,e)=>{
            var g=e.Graphics;var p=probes[selected];
            Tile(g,new Rectangle(1,1,311,65),card,HealthColor(p));
            Ink(g,titles[selected]+"    "+Delay(p)+"     "+p.LivePercent+" loss",12,9,HealthColor(p),16,true);
            Ink(g,(activeGame==null?"NORMAL":"GAMING")+"    /    "+(p.Spike?"SPIKE":p.Health)+"    /    "+(p.Recent.Jitter<0?"—":p.Recent.Jitter.ToString("0.0"))+" ms jitter",12,38,ink,13);
        };
        tips.SetToolTip(f,"Drag to move. Right-click to close.");f.Show();
    }
}
