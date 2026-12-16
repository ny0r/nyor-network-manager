using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Windows.Forms;
using System.Runtime.InteropServices;
using System.Diagnostics;
using System.Media;

partial class Dashboard {
    readonly Dictionary<string,int> options=new Dictionary<string,int>();
    string sound="";
    bool ready,autoOpened,hotkey;
    static bool gradients=true;
    int Get(string key,int fallback=0){int v;return options.TryGetValue(key,out v)?v:fallback;}
    bool On(string key){return Get(key)==1;}
    static void SafeWrite(string file,IEnumerable<string> lines){
        string tmp=file+".tmp";
        File.WriteAllLines(tmp,lines);
        if(File.Exists(file))File.Replace(tmp,file,file+".bak");else File.Move(tmp,file);
    }
    void ReadOptions(){
        foreach(var suffix in new[]{"",".bak"})try{
            var rows=File.ReadAllLines(Local("pro.txt")+suffix);
            if(rows.Length<2||rows.Last()!="end")continue;
            options.Clear();
            foreach(string row in rows.Take(rows.Length-1)){
                int cut=row.IndexOf('=');
                string key=row.Substring(0,cut),value=row.Substring(cut+1);
                if(key=="wav")sound=value;else options[key]=int.Parse(value);
            }
            return;
        }catch{options.Clear();sound="";}
    }
    void Persist(){
        if(!ready||restoring)return;
        try{SafeWrite(Local("pro.txt"),options.Select(k=>k.Key+"="+k.Value).Concat(new[]{"wav="+sound,"end"}));}
        catch(Exception ex){lastNote="Save failed. "+ex.Message;}
    }
    void SaveLayout(){
        var r=WindowState==FormWindowState.Normal?Bounds:RestoreBounds;
        options["x"]=r.X;options["y"]=r.Y;options["w"]=r.Width;options["h"]=r.Height;
        Persist();
    }
    void Change(string key,int val){
        options[key]=val;Persist();
        if(!ready)return;
        if(key=="missHold")guard.Reset();
        if(key=="level")ResetPacing();
        if(key=="shortcut")Rebind();
        if(key=="schedule"||key=="from"||key=="to"||key=="scheduleRate")ApplyMode();
        if(key=="flat"||key=="custom"||key=="clean"){gradients=!On("flat");ApplyTheme();}
        if(key=="rise"||key=="browser"){pacing.Threshold=Get("rise",25);ResetPacing();PublishMode();}
        if(key=="auto"&&activeGame!=null){
            if(val==1&&overlay==null){ToggleOverlay();autoOpened=true;}
            if(val==0&&autoOpened&&overlay!=null)overlay.Close();
        }
        if(overlay!=null)StyleOverlay();
    }
    void Flag(Panel p,string key,string title,int x,int y,int width=225){
        var c=new CheckBox{Text=title,Checked=On(key),FlatStyle=FlatStyle.Flat,ForeColor=ink};
        c.SetBounds(x,y,width,30);p.Controls.Add(c);
        index.Add(new Setting{Title=title,Key=key,View=c,Default=0});
        c.CheckedChanged+=delegate{Change(key,c.Checked?1:0);};
    }
    void Number(Panel p,string key,string title,int x,int y,int min,int max,int def){
        var l=TextAt(title,x,y,224,22,muted,13);p.Controls.Add(l);
        var n=new NumericUpDown{Minimum=min,Maximum=max,Value=Math.Max(min,Math.Min(max,Get(key,def))),BackColor=field,ForeColor=ink,Font=Face(16)};
        n.SetBounds(x,y+26,140,28);p.Controls.Add(n);options[key]=(int)n.Value;
        index.Add(new Setting{Title=title,Key=key,View=n,Default=def});
        n.ValueChanged+=delegate{Change(key,(int)n.Value);};
    }
    void SetupPro(){
        ReadOptions();
        gradients=!On("flat");
        if(Get("w")>=MinimumSize.Width&&Get("h")>=MinimumSize.Height){
            var r=new Rectangle(Get("x"),Get("y"),Get("w"),Get("h"));
            if(Screen.AllScreens.Any(s=>s.WorkingArea.Contains(r))){StartPosition=FormStartPosition.Manual;Bounds=r;}
        }
        var p=extra[6];
        Caption(p,"Appearance & overlay",0,23);
        for(int i=0;i<colors.Length;i++){
            int k=i;
            var sw=ActionAt(p,"",27+35*(i%16),38+31*(i/16),33,delegate{
                theme=k;options.Remove("custom");Persist();ApplyTheme();
                try{SafeWrite(uiFile,new[]{theme.ToString()});}catch(Exception ex){Warn(ex.Message);}
            });
            sw.Height=29;sw.AccessibleName="Theme "+(k+1);sw.BackColor=colors[i];
        }
        ActionAt(p,"Custom color",606,54,158,delegate{
            using(var dlg=new ColorDialog{FullOpen=true,Color=mint})if(dlg.ShowDialog()==DialogResult.OK){
                if(dlg.Color.GetBrightness()<.46){Warn("Choose a lighter accent for contrast.");return;}
                Change("custom",dlg.Color.ToArgb());
            }
        });
        Flag(p,"flat","Flat AMOLED",28,106);
        Flag(p,"clean","Hide mini trends",267,106);
        Flag(p,"noMotion","Reduce motion",512,106);
        Caption(p,"Overlay     /     Shortcut in Settings",151,19);
        Number(p,"opacity","Opacity (%)",28,205,30,100,91);
        Number(p,"font","Text size",267,205,12,24,16);
        Number(p,"width","Width (px)",512,205,320,800,390);
        Flag(p,"lock","Lock position",28,273);
        Flag(p,"pass","Click through",267,273);
        Flag(p,"auto","Show while gaming",512,273);
        Flag(p,"noLoss","Hide loss",28,311);
        Flag(p,"noJitter","Hide jitter",267,311);
        Flag(p,"speed","Show PC traffic",512,311);
        Caption(p,"Drag the overlay to move it. Use the sidebar or shortcut to close it when click-through is on.",355,14);
        ActionAt(p,"Toggle overlay",26,408,165,ToggleOverlay);
        ActionAt(p,"Reset position",204,408,170,delegate{
            options.Remove("ox");options.Remove("oy");if(overlay!=null)PlaceOverlay();Persist();
        });
        Caption(p,"Select a target and chart in Overview. NYOR remembers these choices and the window layout.",464,14);
        p=extra[7];
        Caption(p,"Protection & alerts",0,23);
        Number(p,"ping","High ping (ms)",28,60,10,1000,80);
        Number(p,"rise","Pacing sensitivity (+ms)",267,60,5,200,25);
        Number(p,"browser","Browser Mbps (0 = profile)",512,60,0,1000,0);
        Caption(p,"Lower sensitivity values respond sooner. Browser targets apply when Smart pacing is enabled.",128,14);
        Flag(p,"quiet","Do Not Disturb",28,180);
        Flag(p,"gameAlert","Gaming mode",267,180);
        Flag(p,"netAlert","Offline / back online",512,180);
        Flag(p,"pingAlert","High ping",28,224);
        Flag(p,"busyAlert","Possible congestion",267,224);
        Flag(p,"audio","Play custom WAV",512,224);
        var file=Caption(p,Path.GetFileName(sound),269,14);
        ActionAt(p,"Choose WAV",26,311,150,delegate{
            using(var dlg=new OpenFileDialog{Filter="WAV sound|*.wav"})if(dlg.ShowDialog()==DialogResult.OK){
                if(!LocalSound(dlg.FileName)){Warn("Choose a local WAV under 5 MB.");return;}
                sound=dlg.FileName;file.Text=Path.GetFileName(sound);Persist();PlaySound();
            }
        });
        ActionAt(p,"Backup settings",190,311,165,delegate{BackupPrefs(false);});
        ActionAt(p,"Restore backup",368,311,176,delegate{BackupPrefs(true);});
        Caption(p,"Enable Tray alerts in Overview for network notices. Do Not Disturb suppresses NYOR notifications.",370,14);
        Caption(p,"Backups include profiles, preferences and browser controls. Restoring restarts NYOR.",408,14);
        SetupInsights(extra[4]);SetupReports(extra[5]);
        ready=true;pacing.Threshold=Get("rise",25);ApplyTheme();
        Shown+=delegate{
            if(Environment.OSVersion.Platform==PlatformID.Win32NT){
                hotkey=RegisterHotKey(Handle,164,0x4006,111+Get("shortcut",9));
                if(!hotkey)lastNote="Overlay shortcut unavailable. Use Overlay in the sidebar.";
            }
        };
    }
    readonly string[] settingFiles={"settings.txt","profiles.txt","appearance.txt","monitor.txt","pro.txt","view.txt","autoPause","pacing","adaptive","manual"};
    void BackupPrefs(bool restore){
        string dir=Local("preferences-backup");
        try{
            if(restore){
                if(!File.Exists(Path.Combine(dir,"ready"))){Warn("Create a backup first.");return;}
                if(job!=null||activeGame!=null||installing){Warn("Finish transfers and select Normal first.");return;}
                if(MessageBox.Show(this,"Restore saved settings and restart NYOR?","NYOR",MessageBoxButtons.YesNo)!=DialogResult.Yes)return;
                string undo=Local("before-restore");Directory.CreateDirectory(undo);
                foreach(var name in settingFiles){
                    var source=Path.Combine(dir,name);var dest=Local(name);
                    if(File.Exists(dest))File.Copy(dest,Path.Combine(undo,name),true);
                    if(File.Exists(source))File.Copy(source,dest,true);else File.Delete(dest);
                }
                restoring=true;Application.Restart();
            }else{
                SaveLayout();SafeWrite(Local("view.txt"),new[]{selected.ToString(),graph.ToString()});Directory.CreateDirectory(dir);
                File.Delete(Path.Combine(dir,"ready"));
                foreach(var name in settingFiles){
                    var dest=Path.Combine(dir,name);
                    if(File.Exists(Local(name)))File.Copy(Local(name),dest,true);else File.Delete(dest);
                }
                File.WriteAllText(Path.Combine(dir,"ready"),"1");Warn("Saved a local backup of your settings.");
            }
        }catch(Exception e){restoring=false;Warn(e.Message);}
    }
    bool restoring;
    [DllImport("user32.dll")]static extern bool RegisterHotKey(IntPtr h,int id,int modifiers,int key);
    [DllImport("user32.dll")]static extern bool UnregisterHotKey(IntPtr h,int id);
    [DllImport("user32.dll")]static extern int GetWindowLong(IntPtr h,int key);
    [DllImport("user32.dll")]static extern int SetWindowLong(IntPtr h,int key,int flags);
    protected override void WndProc(ref Message m){
        if(m.Msg==0x312&&m.WParam.ToInt32()==164&&ready&&!exiting){ToggleOverlay();return;}
        base.WndProc(ref m);
    }
    void PlaceOverlay(){
        var area=Screen.FromControl(this).WorkingArea;
        overlay.Location=new Point(Get("ox",area.Right-overlay.Width-20),Get("oy",area.Top+16));
        if(!Screen.AllScreens.Any(s=>s.WorkingArea.Contains(overlay.Bounds)))overlay.Location=area.Location;
    }
    void StyleOverlay(){
        var f=overlay;int size=Get("font",16);
        f.ClientSize=new Size(Math.Max(Get("width",390),size*21),size*(On("speed")?5:4)+10);
        SizeNextOverlay(f,size);
        f.Opacity=Get("opacity",91)/100.0;
        if(Environment.OSVersion.Platform==PlatformID.Win32NT){
            int flags=GetWindowLong(f.Handle,-20);
            SetWindowLong(f.Handle,-20,On("pass")?flags|0x80020:flags&~0x20);
        }
        PlaceOverlay();f.Invalidate();
    }
    void ToggleOverlay(){
        if(overlay!=null){overlay.Close();return;}
        var f=new MiniForm{TopMost=true,ShowInTaskbar=false,FormBorderStyle=FormBorderStyle.None,StartPosition=FormStartPosition.Manual,BackColor=Color.Black};
        overlay=f;StyleOverlay();
        Point grab=Point.Empty;
        f.MouseDown+=(o,e)=>{grab=e.Location;if(e.Button==MouseButtons.Right)f.Close();};
        f.MouseMove+=(o,e)=>{if(!On("lock")&&e.Button==MouseButtons.Left)f.Location=new Point(f.Left+e.X-grab.X,f.Top+e.Y-grab.Y);};
        f.MouseUp+=delegate{options["ox"]=f.Left;options["oy"]=f.Top;Persist();};
        f.FormClosed+=delegate{overlay=null;autoOpened=false;};
        f.Paint+=(o,e)=>{
            var g=e.Graphics;var p=probes[selected];int n=Get("font",16);
            Color c=p.Last>=Get("ping",80)?red:p.Spike?amber:HealthColor(p);
            Tile(g,new Rectangle(1,1,f.ClientSize.Width-3,f.ClientSize.Height-3),card,c);
            if(PaintNextOverlay(g,f,p,n,c))return;
            Ink(g,titles[selected]+"    "+Delay(p)+(On("noLoss")?"":"     "+p.LivePercent+" loss"),12,6,c,n,true);
            Ink(g,(activeGame==null?"NORMAL":"GAMING")+"    /    "+p.Health+(On("noJitter")?"":"    /    "+(p.Recent.Jitter<0?"—":p.Recent.Jitter.ToString("0.0"))+" ms jitter"),12,2*n+3,ink,n-2);
            if(On("speed"))Ink(g,"↓ "+values[0].Text+"      ↑ "+values[1].Text,12,3*n+7,mint,n-2);
        };
        f.Show();
    }
    bool LocalSound(string path){
        try{return Path.IsPathRooted(path)&&!path.StartsWith(@"\\")&&new DriveInfo(Path.GetPathRoot(path)).DriveType==DriveType.Fixed&&Path.GetExtension(path).ToLowerInvariant()==".wav"&&new FileInfo(path).Length<5000000;}catch{return false;}
    }
    void PlaySound(){if(LocalSound(sound))System.Threading.Tasks.Task.Run(()=>{try{using(var player=new SoundPlayer(sound))player.PlaySync();}catch{}});}
    void Notice(string key,string msg){
        if(!ready||exiting||On("quiet")||!alerts.Checked||!On(key))return;
        lastNote=msg;
        try{tray.ShowBalloonTip(4000,"NYOR",msg,ToolTipIcon.Info);}catch(InvalidOperationException){}
        if(On("audio"))PlaySound();
    }
}
