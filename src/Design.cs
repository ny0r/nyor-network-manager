using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Net.NetworkInformation;

partial class Dashboard {
    static Color ink=Color.FromArgb(240,244,249),line=Color.FromArgb(44,49,60);
    static Color[] colors={Color.FromArgb(103,242,201),Color.FromArgb(125,196,255),Color.FromArgb(194,164,255),Color.FromArgb(255,179,137),Color.LightPink,Color.Khaki,Color.Aquamarine,Color.YellowGreen,Color.Plum,Color.Coral,Color.LightSteelBlue,Color.Cyan,Color.FromArgb(255,0xff,0x9d,0xbb),Color.FromArgb(255,0xe1,0xaa,0xff),Color.FromArgb(255,0xf6,0xbd,0x60),Color.FromArgb(255,0xa2,0xd2,0xff),Color.FromArgb(255,0x80,0xed,0x99),Color.FromArgb(255,0x90,0xdb,0xf4),Color.FromArgb(255,0xff,0xd6,0xa5),Color.FromArgb(255,0xfd,0xff,0xb6),Color.FromArgb(255,0xca,0xff,0xbf),Color.FromArgb(255,0x9b,0xf6,0xff),Color.FromArgb(255,0xbd,0xb2,0xff),Color.FromArgb(255,0xff,0xc6,0xff),Color.FromArgb(255,0xff,0xa6,0x9e),Color.FromArgb(255,0x99,0xe2,0xb4),Color.FromArgb(255,0xe9,0xc4,0x6a),Color.FromArgb(255,0xf4,0xa2,0x61),Color.FromArgb(255,0x76,0xca,0xca),Color.FromArgb(255,0xf8,0xc8,0xdc),Color.FromArgb(255,0xe0,0xe1,0xdd),Color.FromArgb(255,0xc1,0xfb,0xa4)};
    Comparison comparison=new Comparison();
    Button[] tabs=new Button[3];
    Button accent,compact;
    ToolTip tips=new ToolTip();
    int graph,theme;
    Form mini;
    string uiFile {get{return Path.Combine(Path.GetDirectoryName(config),"appearance.txt");}}
    [DllImport("dwmapi.dll")]
    static extern int DwmSetWindowAttribute(IntPtr h,int id,ref int v,int size);
    static void Dark(Form f){
        if(Environment.OSVersion.Platform!=PlatformID.Win32NT)return;
        try{int on=1,black=0; DwmSetWindowAttribute(f.Handle,20,ref on,4);DwmSetWindowAttribute(f.Handle,35,ref black,4);}catch(ExternalException){}
    }
    static string Gateway(){
        try{
            var ips=NetworkInterface.GetAllNetworkInterfaces().Where(n=>n.OperationalStatus==OperationalStatus.Up &&
                (n.NetworkInterfaceType==NetworkInterfaceType.Ethernet||n.NetworkInterfaceType==NetworkInterfaceType.Wireless80211))
                .SelectMany(n=>n.GetIPProperties().GatewayAddresses).Select(i=>i.Address)
                .Where(a=>a.AddressFamily==System.Net.Sockets.AddressFamily.InterNetwork && !a.Equals(System.Net.IPAddress.Any))
                .Select(a=>a.ToString()).ToList();
            return ips.FirstOrDefault()??"";
        }catch{return "";}
    }
    static GraphicsPath Shape(Rectangle r,int rad){
        var p=new GraphicsPath();int d=rad*2;
        p.AddArc(r.Left,r.Top,d,d,180,90);p.AddArc(r.Right-d,r.Top,d,d,270,90);
        p.AddArc(r.Right-d,r.Bottom-d,d,d,0,90);p.AddArc(r.Left,r.Bottom-d,d,d,90,90);p.CloseFigure();return p;
    }
    static void Tile(Graphics g,Rectangle rect,Color fill,Color edge,int rad=12){
        g.SmoothingMode=SmoothingMode.AntiAlias;
        using(var p=Shape(rect,rad))using(var brush=new SolidBrush(fill))using(var pen=new Pen(edge)){
            if(gradients&&fill.A==255&&fill.GetBrightness()<.22f){
                using(var gradient=new LinearGradientBrush(rect,Color.FromArgb(fill.R+10,fill.G+10,fill.B+15),fill,35f))g.FillPath(gradient,p);
            }else g.FillPath(brush,p);
            g.DrawPath(pen,p);
        }
    }
    static void Ink(Graphics g,string s,int x,int y,Color col,int size=14,bool heavy=false){
        using(var font=Face(size,heavy))using(var brush=new SolidBrush(col))g.DrawString(s,font,brush,x,y);
    }
    class SoftButton:Button{
        public Action<Graphics> DrawContent;
        int glow;
        bool hot;
        Timer fade=new Timer{Interval=20};
        public SoftButton(){
            DoubleBuffered=true;
            fade.Tick+=delegate{glow+=hot?6:-6;glow=Math.Max(0,Math.Min(30,glow));Invalidate();if(glow==0||glow==30)fade.Stop();};
        }
        protected override void OnMouseEnter(EventArgs e){base.OnMouseEnter(e);hot=true;fade.Start();}
        protected override void OnMouseLeave(EventArgs e){base.OnMouseLeave(e);hot=false;fade.Start();}
        protected override void Dispose(bool disposing){if(disposing)fade.Dispose();base.Dispose(disposing);}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(Parent is MonitorPanel && DrawContent==null?card:Parent.BackColor);
            var r=new Rectangle(1,1,Width-3,Height-3);
            if(DrawContent!=null)DrawContent(g);
            else{
                Tile(g,r,Enabled?BackColor:card,Focused&&ShowFocusCues?Color.White:BackColor,8);
                TextRenderer.DrawText(g,Text,Font,ClientRectangle,Enabled?ForeColor:muted,TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter|TextFormatFlags.NoPrefix);
            }
            if(glow>0 && Enabled)Tile(g,r,Color.FromArgb(glow,Color.White),Color.Transparent,8);
            if(Focused&&ShowFocusCues)ControlPaint.DrawFocusRectangle(g,new Rectangle(6,5,Width-12,Height-10));
        }
    }
    void Style(Button b,bool active){
        b.BackColor=active?mint:field;b.ForeColor=active?Color.Black:ink;
    }
    void SelectTarget(int index){
        selected=index;Animate();
        foreach(var b in select)b.Invalidate();
        monitor.Invalidate();if(mini!=null)mini.Invalidate();
    }
    void ChangeGraph(int index){
        graph=index;Animate();for(int i=0;i<3;i++)Style(tabs[i],i==graph);monitor.Invalidate();
    }
    void ApplyTheme(){
        mint=Get("custom")!=0?Color.FromArgb(Get("custom")):colors[theme];card=Color.FromArgb(12+mint.R/28,14+mint.G/28,20+mint.B/28);NavStyle();accent.Text=new[]{"Mint","Sky","Violet","Peach","Rose","Gold","Lagoon","Lime","Orchid","Ember","Slate","Ice","Berry","Iris","Honey","Cloud","Leaf","Pool","Apricot","Lemon","Pistachio","Arctic","Lilac","Petal","Salmon","Sage","Sand","Clay","Teal","Blush","Fog","Pear"}[theme]+"  /  Color";if(On("rail"))accent.Text="●";
        if(Get("custom")!=0&&!On("rail"))accent.Text="Custom";accent.ForeColor=mint;start.BackColor=mint;bar.BackColor=mint;detected.ForeColor=status.ForeColor=mint;
        foreach(var l in Controls.OfType<Label>())if(l.Text=="NYOR")l.ForeColor=mint;
        values[0].ForeColor=mint;
        for(int i=0;i<3;i++)Style(modes[i],mode==i);
        ChangeGraph(graph);SelectTarget(selected);Invalidate(true);
    }
    string Delay(ProbeStats p){return p.Last==-2?"—":p.Last<0?"Miss":p.Last+" ms";}
    void TargetCard(Graphics g,int i){
        var p=probes[i];int w=select[i].Width;bool active=selected==i;
        Tile(g,new Rectangle(1,1,w-3,128),active?Color.FromArgb(20,29,34):card,active?mint:line);
        Color state=HealthColor(p);
        Ink(g,titles[i],15,11,ink,16,true);
        using(var dot=new SolidBrush(state))g.FillEllipse(dot,w-93,19,7,7);
        Ink(g,p.Health,w-81,12,state,13,true);
        Ink(g,targets[i]==""?"No gateway":targets[i],15,33,muted,12);
        Ink(g,Delay(p),14,53,p.Spike?amber:ink,24,true);
        if(!On("clean")&&p.History.Count>1){
            int first=Math.Max(0,p.History.Count-26),end=w-135;
            double high=Math.Max(20,p.History.Skip(first).Max(v=>v.Ms));
            using(var pen=new Pen(active?mint:muted,1.5f)){
                for(int k=first+1;k<p.History.Count;k++){
                    var prev=p.History[k-1];var now=p.History[k];
                    if(prev.Ms<0||now.Ms<0||end<135)continue;
                    float dx=(end-111)/25f,x=end-(p.History.Count-1-k)*dx;
                    g.DrawLine(pen,x-dx,78-(float)(prev.Ms/high*20),x,78-(float)(now.Ms/high*20));
                }
            }
        }
        Ink(g,"Jitter   "+(p.Recent.Jitter<0?"—":p.Recent.Jitter.ToString("0.0")+" ms"),w-128,62,muted,13);
        Ink(g,"Last 60",15,89,muted,12);Ink(g,"5 min",w/3+8,89,muted,12);Ink(g,"Session",w*2/3,89,muted,12);
        Ink(g,p.LivePercent,15,104,state,14,true);
        Ink(g,ProbeStats.Percent(p.WindowLost,p.History.Count),w/3+8,104,ink,14,true);
        Ink(g,ProbeStats.Percent(p.Lost,p.Sent),w*2/3,104,ink,14,true);
    }
    void SetupMonitor(){
        targets[0]=Gateway();
        toggle=Btn("Gaming and files",0,0,153,delegate{
            Page(1);
        });
        compact=Btn("Compact",0,0,106,ShowMini);
        accent=Btn("",0,0,123,delegate{
            options.Remove("custom");Persist();theme=(theme+1)%colors.Length;ApplyTheme();
            try{Directory.CreateDirectory(Path.GetDirectoryName(config));File.WriteAllText(uiFile,theme.ToString());}
            catch(Exception ex){Warn(ex.Message);}
        });
        tips.SetToolTip(accent,"Cycle accent color");tips.SetToolTip(compact,"Open a small always-on-top monitor");
        Place(monitor,0,60,ClientSize.Width,ClientSize.Height-123);
        monitor.Paint+=PaintMonitor;
        for(int i=0;i<3;i++){
            int j=i;
            var b=(SoftButton)Btn(titles[i],0,0,240,delegate{SelectTarget(j);});
            b.DrawContent=g=>TargetCard(g,j);b.AccessibleName="Inspect "+titles[i];select[i]=b;
            monitor.Controls.Add(b);
            tabs[i]=Btn(new[]{"Loss","Ping","Jitter"}[i],0,0,73,delegate{ChangeGraph(j);});
            monitor.Controls.Add(tabs[i]);
        }
        timeout=new NumericUpDown{Font=Face(15),BackColor=field,ForeColor=Color.White,Minimum=250,Maximum=5000,Increment=50,Value=850};
        alerts=new CheckBox{Text="Tray alerts",FlatStyle=FlatStyle.Flat,Checked=true,ForeColor=ink};
        monitor.Controls.Add(timeout);monitor.Controls.Add(alerts);
        saveNet=Btn("Save prefs",0,0,118,delegate{
            try{
                Directory.CreateDirectory(Path.GetDirectoryName(config));
                SafeWrite(prefs,new[]{timeout.Value.ToString(),alerts.Checked.ToString()});
                lastNote="Monitoring preferences saved";monitor.Invalidate();
            }catch(Exception ex){Warn(ex.Message);}
        });monitor.Controls.Add(saveNet);
        try{
            if(File.Exists(prefs)){
                var lines=File.ReadAllLines(prefs);int ms;bool on;
                if(lines.Length==2 && int.TryParse(lines[0],out ms) && ms>=250 && ms<=5000 && bool.TryParse(lines[1],out on)){
                    timeout.Value=ms;alerts.Checked=on;
                }
            }
            int t;if(File.Exists(uiFile)&&int.TryParse(File.ReadAllText(uiFile),out t)&&t>=0&&t<colors.Length)theme=t;
        }catch(Exception ex){Warn(ex.Message);}
        ApplyTheme();Arrange();
    }
    Button saveNet,hideBtn,exitBtn;
    void Arrange(){
        if(saveNet==null || WindowState==FormWindowState.Minimized)return;
        int w=ClientSize.Width,h=ClientSize.Height;
        int rail=On("rail")?60:150;w-=rail;monitor.SetBounds(rail,60,w,h-123);foreach(var page in extra)if(page!=null)page.Bounds=monitor.Bounds;int a=monitor.Height;
        for(int i=0;i<3;i++){
            int x=24+i*(w-36)/3;
            select[i].SetBounds(x,39,24+(i+1)*(w-36)/3-x-12,132);
            tabs[i].SetBounds(w-277+79*i,187,74,32);
        }
        timeout.SetBounds(116,a-33,85,26);alerts.SetBounds(221,a-35,110,28);
        saveNet.SetBounds(w-146,a-38,122,34);
        startup.Top=h-46;compact.SetBounds(14,518,rail-17,34);
        accent.SetBounds(14,553,rail-17,34);w+=rail;hideBtn.SetBounds(w-157,h-49,64,34);exitBtn.SetBounds(w-87,h-49,64,34);
        status.Left=w-385;
        int column=(w-200)/5;
        for(int i=0;i<5;i++){
            values[i].Left=metricLabels[i].Left=175+column*i;
            values[i].Width=metricLabels[i].Width=column-3;
        }
        monitor.Invalidate(true);Invalidate();
    }
    void PaintMonitor(object sender,PaintEventArgs e){
        var g=e.Graphics;int w=monitor.Width,h=monitor.Height;
        Ink(g,"Network health",23,1,ink,21,true);
        DashboardWidgets(g,w);
        Ink(g,"Session    "+((int)session.Elapsed.TotalHours).ToString("00")+session.Elapsed.ToString(@"\:mm\:ss"),w-183,6,muted,14);
        var p=probes[selected];
        int bottom=h-150;
        Tile(g,new Rectangle(24,179,w-48,h-272),card,line);
        Ink(g,titles[selected]+"    /    "+new[]{"Rolling loss","Ping","Jitter"}[graph],40,192,ink,17,true);
        Ink(g,"5 min    •    "+p.History.Count(v=>v.Spike)+" spikes",w-430,196,muted,13);
        if(p.Warming&&graph==0)Ink(g,"Sampling   "+p.Recent.Data.Count+" / 10",130,245,muted,14);
        var state=g.Save();g.SetClip(new Rectangle((int)(w*(1-reveal)),0,w,h));DrawHistory(g,p,w,bottom);g.Restore(state);
        Ink(g,"Last 60    "+p.LiveLost+" / "+p.Recent.Data.Count+" missed     •     5 min    "+p.WindowLost+" / "+p.History.Count+" missed",41,bottom+8,muted,13);
        Ink(g,"Session    "+p.Sent+" sent      "+p.Received+" received      "+p.Lost+" missed      "+p.Errors+" local errors",41,bottom+29,ink,14,true);
        Ink(g,"Both internet targets missed while router replied     "+comparison.Both+" / "+comparison.Count+" recent rounds",23,h-86,comparison.Both>0?amber:muted,14,true);
        bool spike=session.ElapsedMilliseconds-p.LastSpike<8000;
        Ink(g,spike?titles[selected]+" latency spike    "+p.SpikeMs+" ms":lastNote,23,h-65,spike?amber:lilac,13);
        Ink(g,"Timeout ms",23,h-31,muted,14);
    }
    void DrawHistory(Graphics g,ProbeStats p,int w,int bottom){
        var a=p.History;int top=231;
        if(bottom<=top)return;
        Func<ProbeStats.Point,double> value=v=>graph==0?v.Rolling:graph==1?v.Ms:v.Jitter;
        double step=graph==0?5:10;
        double max=Math.Max(1,Math.Ceiling(a.Select(value).DefaultIfEmpty(0).Max()/step))*step;
        string unit=graph==0?"%":" ms";
        using(var grid=new Pen(line))for(int i=0;i<=4;i++){
            int y=top+(bottom-top)*i/4;g.DrawLine(grid,108,y,w-45,y);
            if(i%2==0)Ink(g,(max*(4-i)/4).ToString("0.#")+unit,39,y-9,muted,12);
        }
        long now=session.ElapsedMilliseconds;
        if(a.Count==0 && graph!=0){Ink(g,"Waiting for a valid probe",130,top+5,muted);return;}
        using(var pen=new Pen(mint,2))using(var dot=new SolidBrush(amber))using(var ok=new SolidBrush(mint)){
            PointF last=new PointF();long prior=long.MinValue;
            foreach(var v in a){
                float x=(float)(w-46-(w-155)*(now-v.At)/300000.0);
                if(x<108)continue;
                double n=value(v);var pt=new PointF(x,(float)(bottom-Math.Max(0,n)*(bottom-top)/max));
                if(n>=0){
                    if(prior!=long.MinValue && v.At-prior<8000)g.DrawLine(pen,last,pt);
                    g.FillEllipse(ok,x-1,pt.Y-1,2,2);last=pt;prior=v.At;
                }else prior=long.MinValue;
                if((v.Ms<0&&graph!=0)||(v.Ms<0&&n>=0)||(graph==1&&v.Spike))g.FillEllipse(dot,x-3,pt.Y-3,6,6);
            }
        }
    }
    class MiniForm:Form {public MiniForm(){DoubleBuffered=true;}}
    void ShowMini(){
        if(mini!=null){mini.Activate();return;}
        var f=new MiniForm{Text="NYOR   /   Double-click to restore",TopMost=true,BackColor=Color.Black,FormBorderStyle=FormBorderStyle.FixedToolWindow,StartPosition=FormStartPosition.Manual,ClientSize=new Size(355,108)};
        mini=f;var bounds=Screen.FromControl(this).WorkingArea;
        f.Location=new Point(bounds.Right-365,bounds.Top+34);
        f.Paint+=(o,e)=>{
            var g=e.Graphics;var p=probes[selected];
            Ink(g,titles[selected]+"    •    "+p.Health,11,7,HealthColor(p),14,true);
            Ink(g,Delay(p)+"     "+p.LivePercent+" loss",166,7,ink,14,true);
            Ink(g,"Down  "+values[0].Text+"      Up  "+values[1].Text,11,32,muted,14);
            Ink(g,status.Text,11,56,mint,13,true);
            Ink(g,activeGame==null?"Click to cycle targets":activeGame+"   "+gameClock.Elapsed.ToString(@"hh\:mm\:ss"),11,80,ink,13);
        };
        f.Click+=delegate{SelectTarget((selected+1)%3);};f.DoubleClick+=delegate{f.Close();};
        f.FormClosed+=delegate{mini=null;miniAuto=false;if(!exiting)Reveal();};
        f.Show();Dark(f);Hide();
    }
}
