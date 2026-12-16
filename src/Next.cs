using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.Linq;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Net;
using System.Net.Sockets;

public class Guard {
    int consecutive;
    long until,next;
    public void Reset(){until=next=consecutive=0;}
    public bool Hold(long now){return now<until;}
    public void Check(int[] a,long now,bool enabled){
        if(!enabled){Reset();return;}
        consecutive=a[0]>=0&&a[1]==-1&&a[2]==-1?consecutive+1:0;
        if(consecutive>=3&&now>=next){until=now+8000;next=now+30000;consecutive=0;}
    }
    public static bool Scheduled(int hour,int start,int end){
        return start<end?hour>=start&&hour<end:start>end&&(hour>=start||hour<end);
    }
}
partial class Dashboard{
    Button fold,overlayBtn;
    bool miniAuto;
    Guard guard=new Guard();
    bool Scheduled{get{return On("schedule")&&Guard.Scheduled(DateTime.Now.Hour,Get("from",19),Get("to",23));}}
    bool GuardHold{get{return On("missHold")&&adapt.Checked&&guard.Hold(session.ElapsedMilliseconds);}}
    string GameKey(string game){return "game."+Convert.ToBase64String(System.Text.Encoding.UTF8.GetBytes(game.ToLowerInvariant())).TrimEnd('=');}
    int RuleRate{get{return playing==null?Get("browser"):Get(GameKey(playing),Get("browser"));}}
    int Sensitivity{get{
        int style=playing==null?Get("level",1):Get(GameKey(playing)+".level",Get("level",1));
        return style==0?Math.Max(5,Get("rise",25)/2):style==2?Get("rise",25)*2:Get("rise",25);
    }}
    string Readiness(){
        var p=probes[1];int score=LinkCheck.Score(p);
        return health.Offline?"Check link":score<0?"Sampling":score<60||p.Alarm?"Unstable":score<85||p.Last<0||p.Last>=Get("ping",80)?"Watch":"Ready";
    }
    void Rail(){
        bool small=On("rail");fold.Text=small?"›":"‹";
        foreach(var b in nav)b.Width=small?43:132;
        fold.Left=small?12:108;
        foreach(var l in Controls.OfType<Label>())if(l.Text=="NYOR")l.Visible=!small;
        overlayBtn.Width=small?43:133;overlayBtn.Text=small?"O":"Overlay";compact.Text=small?"C":"Compact";
        tips.SetToolTip(overlayBtn,"Toggle overlay");ApplyTheme();Arrange();
    }
    static readonly string[] vectors={
        "1,10 5,10 8,3 12,16 15,10 20,10","4,2 17,10 4,18 4,2","2,17 2,14 7,11 13,11 18,14 18,17|7,4 10,1 13,4 13,7 10,10 7,7 7,4",
        "5,18 5,2|1,6 5,2 9,6|15,2 15,18|11,14 15,18 19,14","10,1 10,13|5,8 10,13 15,8|2,14 2,18 18,18 18,14","2,9 4,4 10,2 16,4 19,10 16,16 10,18 4,16|10,5 10,10 14,12",
        "1,3 19,3 19,15 1,15 1,3|6,19 14,19|4,9 7,9 9,6 12,12 14,9 16,9","3,17 3,11|9,17 9,4|15,17 15,7","2,17 4,12 15,1 19,5 8,16 2,17|12,4 16,8",
        "2,15 4,12 4,7 6,3 14,3 16,7 16,12 18,15 2,15|8,18 12,18","12,1 3,11 9,11 7,19 17,8 11,8 12,1","2,3 18,3 18,17 2,17 2,3|5,7 8,10 5,13|10,13 15,13",
        "1,5 19,5|1,10 19,10|1,15 19,15|6,3 6,7|14,8 14,12|8,13 8,17","2,2 8,2 8,8 2,8 2,2|12,2 18,2 18,8 12,8 12,2|2,12 8,12 8,18 2,18 2,12|12,12 18,12 18,18 12,18 12,12"};
    static PointF[][][] paths=vectors.Select(icon=>icon.Split('|').Select(path=>path.Split(' ').Select(pair=>new PointF(int.Parse(pair.Split(',')[0]),int.Parse(pair.Split(',')[1]))).ToArray()).ToArray()).ToArray();
    static void IconPath(Graphics g,int index,Color c){
        var state=g.Save();g.TranslateTransform(10,7);g.ScaleTransform(.82f,.82f);
        using(var pen=new Pen(c,2){LineJoin=LineJoin.Round})foreach(var path in paths[index])g.DrawLines(pen,path);
        g.Restore(state);
    }
    Timer gauge=new Timer{Interval=30};float displayed;int wanted;
    void DashboardWidgets(Graphics g,int w){
        if(!On("hideScore")){
            using(var pen=new Pen(line,3))g.DrawEllipse(pen,219,3,30,30);
            using(var pen=new Pen(mint,3))g.DrawArc(pen,219,3,30,30,-90,Math.Max(.1f,displayed*3.6f));
            Ink(g,wanted<0?"–":wanted.ToString(),wanted>=100?222:226,10,ink,11,true);
            Ink(g,Readiness(),259,8,mint,14,true);
        }
        if(!On("hideRates")){
            Ink(g,"↓ "+values[0].Text,355,8,mint,13,true);Ink(g,"↑ "+values[1].Text,482,8,lilac,13,true);
            if(w>=940){
                double peakRate=Math.Max(1,down.Concat(up).DefaultIfEmpty(1).Max());
                foreach(var series in new[]{down,up})using(var pen=new Pen(series==down?mint:lilac,1.5f))
                    for(int j=1;j<series.Count;j++)g.DrawLine(pen,604+2*j,31-(float)(series[j-1]*26/peakRate),606+2*j,31-(float)(series[j]*26/peakRate));
            }
        }
    }
    void SetupNext(){
        gauge.Tick+=delegate{displayed+=(Math.Max(0,wanted)-displayed)*.32f;
            if(!Visible||!monitor.Visible||Math.Abs(displayed-Math.Max(0,wanted))<.4f){displayed=Math.Max(0,wanted);gauge.Stop();}
            monitor.Invalidate(new Rectangle(216,0,38,38));};
        var p=extra[8];
        Caption(p,"Automation",0,23);
        Caption(p,"Protection     /     0 Aggressive     •     1 Balanced     •     2 Relaxed",43,16);
        Number(p,"level","Default protection",26,84,0,2,1);
        Flag(p,"missHold","Pause on repeated misses",262,104,250);
        Flag(p,"summary","Session summary",532,104);
        Caption(p,"Daily schedule     /     Local time, Auto only. A detected game takes precedence.",158,16);
        Flag(p,"schedule","Enable schedule",26,211);
        Number(p,"from","Start hour",253,192,0,23,19);Number(p,"to","End hour",418,192,0,23,23);
        Number(p,"scheduleRate","Limit (Mbps)",582,192,1,1000,20);
        Flag(p,"miniAuto","Automatic compact mode",26,264,240);
        Flag(p,"background","Background traffic warning",269,264,264);
        Flag(p,"hideScore","Hide readiness",547,264);
        Caption(p,"Game rules     /     Add the process in Profiles first. These rules override browser targets.",318,15);
        var game=new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,BackColor=field,ForeColor=ink,FlatStyle=FlatStyle.Flat};
        game.SetBounds(27,369,199,32);p.Controls.Add(game);
        game.DropDown+=delegate{game.Items.Clear();game.Items.AddRange(profiles.Keys.Cast<object>().ToArray());};
        var style=new ComboBox{DropDownStyle=ComboBoxStyle.DropDownList,BackColor=field,ForeColor=ink,FlatStyle=FlatStyle.Flat};
        style.Items.AddRange(new[]{"Aggressive","Balanced","Relaxed"});style.SelectedIndex=1;style.SetBounds(238,369,140,32);p.Controls.Add(style);
        var rate=new NumericUpDown{Minimum=0,Maximum=1000,BackColor=field,ForeColor=ink};rate.SetBounds(390,369,90,32);p.Controls.Add(rate);
        game.SelectedIndexChanged+=delegate{if(game.Text.Length>0){string id=GameKey(game.Text);style.SelectedIndex=Math.Max(0,Math.Min(2,Get(id+".level",Get("level"))));rate.Value=Math.Max(0,Math.Min(1000,Get(id,Get("browser"))));}};
        var outcome=Caption(p,"Browser Mbps     /     0 follows the game profile. Smart pacing must be enabled.",411,14);
        Action<bool> rule=save=>{
            if(!profiles.ContainsKey(game.Text)){outcome.Text="Select a saved profile first.";return;}
            string id=GameKey(game.Text);
            if(save){options[id]=(int)rate.Value;options[id+".level"]=style.SelectedIndex;}
            else{options.Remove(id);options.Remove(id+".level");}
            Persist();ResetPacing();outcome.Text=game.Text+(save?"   •   Rule saved":"   •   Using defaults");
        };
        ActionAt(p,"Save rule",494,364,120,delegate{rule(true);});ActionAt(p,"Clear rule",624,364,120,delegate{rule(false);});
        Caption(p,"Adaptive protection requires Adjust target with ping. Equal start and end hours disable the schedule.",462,14);
        SetupTools(extra[9]);SetupSettings(extra[10]);Rail();
    }
    class Setting{
        public string Title,Key;public Control View;public int Default;
        public override string ToString(){return Title;}
        public void Set(int value){
            if(View is CheckBox)((CheckBox)View).Checked=value==1;
            else ((NumericUpDown)View).Value=value;
        }
        public bool Valid(int v){var n=View as NumericUpDown;return n==null?v==0||v==1:v>=n.Minimum&&v<=n.Maximum;}
    }
    List<Setting> index=new List<Setting>();
    void SetupSettings(Panel p){
        Caption(p,"Settings",0,23);
        var search=Box(26,53,353);p.Controls.Add(search);
        search.AccessibleName="Search settings";
        var list=new ListBox{BackColor=card,ForeColor=ink,BorderStyle=BorderStyle.None,Font=Face(15)};
        list.SetBounds(26,97,354,286);p.Controls.Add(list);
        Number(p,"shortcut","Overlay    Ctrl + Shift + F key",412,51,1,12,9);
        Number(p,"layout","Overlay    0 Classic / 1 Bar / 2 Full",412,119,0,2,0);
        Flag(p,"hideRates","Hide dashboard speeds",412,188,350);
        Flag(p,"hardware","CPU, RAM and GPU metrics",412,228,350);
        ActionAt(p,"FPS source",412,279,148,PickFps);
        ActionAt(p,"Security review",576,279,149,delegate{Page(4);});
        ActionAt(p,"Export settings",412,329,148,delegate{ConfigFile(false);});
        ActionAt(p,"Import settings",576,329,149,delegate{ConfigFile(true);});
        Action filter=delegate{list.Items.Clear();foreach(var s in index.Where(v=>v.Title.IndexOf(search.Text,StringComparison.OrdinalIgnoreCase)>=0))list.Items.Add(s);if(list.Items.Count>0)list.SelectedIndex=0;};
        search.TextChanged+=delegate{filter();};filter();
        Action jump=delegate{var s=list.SelectedItem as Setting;if(s==null)return;Page(Array.IndexOf(extra,(Panel)s.View.Parent)+2);s.View.Focus();};
        list.DoubleClick+=delegate{jump();};
        ActionAt(p,"Open setting",26,390,162,jump);
        ActionAt(p,"Reset selected",197,390,180,delegate{var s=list.SelectedItem as Setting;if(s!=null)s.Set(s.Default);});
        Caption(p,"Search on the left. Double-click a setting to edit it. Import and export cover the listed preferences.",450,14);
        Caption(p,"Bar and Full show a live graph. Full includes optional hardware metrics and an FPS source.",480,14);
    }
    void ConfigFile(bool import){
        using(FileDialog d=import?(FileDialog)new OpenFileDialog():new SaveFileDialog()){
            d.Filter="NYOR preferences|*.nyor";if(d.ShowDialog()!=DialogResult.OK)return;
            try{
                if(!import){File.WriteAllLines(d.FileName,index.Select(s=>s.Key+"="+Get(s.Key,s.Default)));return;}
                if(new FileInfo(d.FileName).Length>16384)throw new IOException("Unexpected file size.");
                var changes=new Dictionary<Setting,int>();
                foreach(string row in File.ReadAllLines(d.FileName)){
                    var a=row.Split('=');var item=index.FirstOrDefault(s=>s.Key==a[0]);int n;
                    if(a.Length!=2||item==null||!int.TryParse(a[1],out n)||!item.Valid(n))throw new IOException("Invalid preference file.");
                    changes.Add(item,n);
                }
                if(changes.Count>0&&MessageBox.Show(this,"Apply "+changes.Count+" listed preferences?","NYOR",MessageBoxButtons.YesNo)==DialogResult.Yes)
                    foreach(var change in changes)change.Key.Set(change.Value);
            }catch(Exception e){Warn(e.Message);}
        }
    }
    void Rebind(){
        if(Environment.OSVersion.Platform!=PlatformID.Win32NT)return;
        if(hotkey)UnregisterHotKey(Handle,164);
        hotkey=RegisterHotKey(Handle,164,0x4006,111+Get("shortcut",9));
        if(!hotkey)Warn("Shortcut already in use. Choose another function key.");
    }
}
