using System;
using System.Drawing;
using System.Windows.Forms;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.IO;
using System.Text;
using System.Net;
using System.Net.Sockets;
using System.Threading.Tasks;
using System.Globalization;

partial class Dashboard {
    Label patterns,daily,lookup,summaryLine;
    ListBox days;
    Dictionary<string,long[]> trafficDays=new Dictionary<string,long[]>();
    long saveDue,hardwareDue,lastBackground=-120000;
    int otherCount;
    string today;
    void CountTraffic(long rx,long tx){
        if(!ready)return;
        string date=DateTime.Now.ToString("yyyy-MM-dd",CultureInfo.InvariantCulture);
        if(!trafficDays.ContainsKey(date))trafficDays[date]=new long[2];
        var pair=trafficDays[date];pair[0]+=rx;pair[1]+=tx;today=date;
        if(session.ElapsedMilliseconds>=saveDue)SaveTraffic();
    }
    void SaveTraffic(){
        saveDue=session.ElapsedMilliseconds+60000;
        if(trafficDays.Count==0)return;
        try{SafeWrite(Local("daily.txt"),trafficDays.OrderByDescending(x=>x.Key).Take(31).Select(x=>x.Key+"|"+x.Value[0]+"|"+x.Value[1]));}
        catch(Exception e){lastNote=e.Message;}
    }
    void SetupTools(Panel p){
        try{if(File.Exists(Local("daily.txt")))foreach(var row in File.ReadLines(Local("daily.txt")).Take(31)){
            var a=row.Split('|');long rx,tx;DateTime date;
            if(a.Length==3&&DateTime.TryParseExact(a[0],"yyyy-MM-dd",CultureInfo.InvariantCulture,DateTimeStyles.None,out date)&&long.TryParse(a[1],out rx)&&long.TryParse(a[2],out tx)&&rx>=0&&tx>=0)trafficDays[a[0]]=new[]{rx,tx};
        }}catch(Exception e){lastNote=e.Message;}
        Caption(p,"Network tools",0,23);
        patterns=Caption(p,"Sampling",44,16);
        summaryLine=Caption(p,"",82,14);
        lookup=Caption(p,"Optional DNS test     /     Three example.com queries per resolver",124,14);
        ActionAt(p,"Benchmark DNS",26,166,165,TestDns);
        ActionAt(p,"Save report",207,166,145,SaveDiagnosis);
        Caption(p,"PC traffic history",231,20);
        daily=Caption(p,"Waiting for traffic",270,15);
        days=new ListBox{BackColor=card,ForeColor=ink,Font=Face(15),BorderStyle=BorderStyle.None};
        days.SetBounds(28,315,p.Width-56,p.Height-389);days.Anchor=AnchorStyles.Left|AnchorStyles.Right|AnchorStyles.Top|AnchorStyles.Bottom;p.Controls.Add(days);
        var foot=Caption(p,"Adapter totals while NYOR is running. Last 31 recorded dates. See Diagnostics for active downloads.",p.Height-54,14);
        foot.Anchor=AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right;
    }
    static string Pattern(ProbeStats p){
        int streak=0,max=0;
        foreach(int ms in p.Recent.Data){streak=ms<0?streak+1:0;max=Math.Max(streak,max);}
        return p.LiveLost+" missed, "+max+" consecutive";
    }
    void ToolsText(){
        if(days==null)return;
        patterns.Text="Last 60     •     Cloudflare "+Pattern(probes[1])+"      Google "+Pattern(probes[2]);
        summaryLine.Text=advice.Text;
        var pair=today==null?new long[2]:trafficDays[today];
        daily.Text="Today    ↓ "+(pair[0]/1e6).ToString("0.0")+" MB     ↑ "+(pair[1]/1e6).ToString("0.0")+" MB     •    60-s download peak "+down.DefaultIfEmpty(0).Max().ToString("0.0")+" Mbps";
        string[] rows=trafficDays.OrderByDescending(a=>a.Key).Where(a=>a.Key!=today).Take(30).Select(a=>a.Key+"        ↓ "+(a.Value[0]/1e6).ToString("0.0")+" MB       ↑ "+(a.Value[1]/1e6).ToString("0.0")+" MB").ToArray();
        if(rows.Length==0)rows=new[]{"Earlier totals appear after the next local day."};
        if(!days.Items.Cast<string>().SequenceEqual(rows)){days.Items.Clear();days.Items.AddRange(rows);}
    }
    static string QueryTime(string ip){
        var samples=new List<long>();
        for(int j=0;j<3;j++)try{
            using(var udp=new UdpClient(AddressFamily.InterNetwork)){
                udp.Client.ReceiveTimeout=1400;udp.Connect(IPAddress.Parse(ip),53);
                byte[] b={0,0,1,0,0,1,0,0,0,0,0,0,7,101,120,97,109,112,108,101,3,99,111,109,0,0,1,0,1};
                var id=Guid.NewGuid().ToByteArray();b[0]=id[0];b[1]=id[1];
                var sw=Stopwatch.StartNew();udp.Send(b,b.Length);IPEndPoint source=null;
                var reply=udp.Receive(ref source);
                if(reply.Length>=b.Length&&reply[0]==b[0]&&reply[1]==b[1]&&(reply[2]&128)!=0&&(reply[3]&15)==0&&(reply[6]+reply[7])>0)samples.Add(sw.ElapsedMilliseconds);
            }
        }catch(SocketException){}
        return ip+"   "+(samples.Count==0?"Unavailable":samples.Average().ToString("0.0")+" ms ("+samples.Count+"/3)");
    }
    bool testingDns;
    async void TestDns(){
        if(testingDns)return;
        testingDns=true;lookup.Text="Checking Cloudflare and Google DNS…";
        try{
            var results=await Task.WhenAll(Task.Run(()=>QueryTime("1.1.1.1")),Task.Run(()=>QueryTime("8.8.8.8")));
            if(!exiting)lookup.Text="DNS average      "+string.Join("        ",results);
        }catch(Exception e){if(!exiting)lookup.Text=e.Message;}finally{testingDns=false;}
    }
    void SaveDiagnosis(){
        using(var d=new SaveFileDialog{Filter="Text report|*.txt",FileName="NYOR-network.txt"}){
            if(d.ShowDialog()!=DialogResult.OK)return;
            try{
                File.WriteAllLines(d.FileName,new[]{"NYOR 1.7.0     "+DateTime.Now.ToString("s"),Readiness(),summaryLine.Text,patterns.Text,lookup.Text,daily.Text}
                    .Concat(probes.Select((p,i)=>titles[i]+"   "+Delay(p)+"    "+p.Lost+"/"+p.Sent+" missed    "+p.Spikes+" spikes    "+p.Errors+" local errors")));
            }catch(Exception e){Warn(e.Message);}
        }
    }
    void NextSample(int[] a){
        wanted=LinkCheck.Score(probes[1]);
        if(On("noMotion")||!Visible||!monitor.Visible)displayed=Math.Max(0,wanted);
        else if(Math.Abs(displayed-Math.Max(0,wanted))>.4f)gauge.Start();
        guard.Check(a,session.ElapsedMilliseconds,activeGame!=null&&online&&smart.Checked&&protect.Checked&&adapt.Checked&&On("missHold"));
        otherCount=activeGame!=null&&down.LastOrDefault()>appRates.Sum()+4?otherCount+1:0;
        if(otherCount>=5&&session.ElapsedMilliseconds-lastBackground>120000){Notice("background","PC download exceeds tracked files. Check Resource Monitor.");lastBackground=session.ElapsedMilliseconds;}
        if(current==11&&Visible)ToolsText();
        if(overlay!=null&&Get("layout")==2&&!reading&&session.ElapsedMilliseconds>=hardwareDue)UpdateHardware();
    }
    string hardware="",fpsPath="";
    bool reading;
    void PickFps(){
        using(var d=new OpenFileDialog{Filter="Live PresentMon CSV|*.csv"}){
            if(d.ShowDialog()!=DialogResult.OK)return;
            fpsPath=d.FileName;hardwareDue=0;Warn("Full overlay uses recent MsBetweenPresents or FrameTime rows for this session. Capture one game per file.");
        }
    }
    internal static string Fps(string path){
        if(string.IsNullOrEmpty(path)||DateTime.UtcNow-File.GetLastWriteTimeUtc(path)>TimeSpan.FromSeconds(5))return "—";
        using(var stream=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)){
            var buf=new byte[65536];int n=stream.Read(buf,0,4096);
            var header=Encoding.UTF8.GetString(buf,0,n).Split('\n')[0].Split(',');
            int col=Array.FindIndex(header,h=>h.Trim().Trim('"')=="MsBetweenPresents"||h.Trim().Trim('"')=="FrameTime");
            if(col<0)return "—";
            stream.Position=Math.Max(0,stream.Length-buf.Length);n=stream.Read(buf,0,buf.Length);
            var times=new List<double>();
            foreach(var row in Encoding.UTF8.GetString(buf,0,n).Split('\n').Reverse().Skip(1).Take(120)){
                var data=row.Split(',');double ms;
                if(data.Length==header.Length&&double.TryParse(data[col],NumberStyles.Float,CultureInfo.InvariantCulture,out ms)&&ms>0&&ms<10000)times.Add(ms);
            }
            return times.Count<3?"—":(1000/times.Average()).ToString("0");
        }
    }
    static string Performance(bool enabled,string file){
        string fps="—";try{fps=Fps(file);}catch{}
        if(!enabled)return "FPS "+fps;
        string cpu="—",ram="—",gpu="—";
        var counters=new List<PerformanceCounter>();
        try{
            try{var c=new PerformanceCounter("Processor","% Processor Time","_Total",true);counters.Add(c);c.NextValue();}catch{}
            try{using(var m=new PerformanceCounter("Memory","Available MBytes",true))ram=(m.NextValue()/1024).ToString("0.0")+"G free";}catch{}
            bool hasCpu=counters.Count==1;
            try{
                var category=new PerformanceCounterCategory("GPU Engine");
                foreach(var id in category.GetInstanceNames().Where(v=>v.EndsWith("engtype_3D")).Take(48)){
                    var c=new PerformanceCounter("GPU Engine","Utilization Percentage",id,true);counters.Add(c);c.NextValue();
                }
            }catch{}
            System.Threading.Thread.Sleep(400);
            if(hasCpu)try{cpu=counters[0].NextValue().ToString("0")+"%";}catch{}
            double sum=0;bool valid=false;
            foreach(var c in counters.Skip(hasCpu?1:0))try{sum+=c.NextValue();valid=true;}catch{}
            if(valid)gpu=Math.Min(100,sum).ToString("0")+"%";
        }finally{foreach(var c in counters)c.Dispose();}
        return "CPU "+cpu+"    RAM "+ram+"    3D ~"+gpu+"    FPS "+fps;
    }
    async void UpdateHardware(){
        reading=true;hardwareDue=session.ElapsedMilliseconds+4000;
        string file=fpsPath;bool enabled=On("hardware");
        try{hardware=await Task.Run(()=>Performance(enabled,file));}catch{hardware="Performance counters unavailable";}finally{reading=false;}
    }
    void SizeNextOverlay(Form f,int n){
        if(Get("layout")==1)f.ClientSize=new Size(Math.Max(f.Width,n*29),n+24);
        if(Get("layout")==2)f.ClientSize=new Size(Math.Max(f.Width,n*30),n*7+22);
    }
    bool PaintNextOverlay(Graphics g,Form f,ProbeStats p,int n,Color c){
        int layout=Get("layout");
        if(layout==0)return false;
        var data=p.Recent.Data;
        int left=layout==1?f.Width-104:12,top=layout==1?9:3*n+8;
        float dx=(f.Width-14-left)/59f;
        float scale=(layout==1?n+4:n*2)/(float)Math.Max(30,data.DefaultIfEmpty(0).Max());
        using(var pen=new Pen(c,1.6f))for(int i=1;i<data.Count;i++){
            if(data[i]<0||data[i-1]<0)continue;
            int y=top+(layout==1?n+4:n*2);
            g.DrawLine(pen,left+(i-1)*dx,y-data[i-1]*scale,left+i*dx,y-data[i]*scale);
        }
        Ink(g,titles[selected]+"   "+Delay(p)+(On("noLoss")?"":"    "+p.LivePercent+" loss")+"   "+(activeGame==null?"":"GAME"),11,8,c,n-1,true);
        if(layout==2){
            Ink(g,(On("noJitter")?"":p.Recent.Jitter<0?"Jitter —":"Jitter "+p.Recent.Jitter.ToString("0.0")+" ms")+"    ↓ "+values[0].Text+"    ↑ "+values[1].Text,11,n+14,ink,n-2);
            Ink(g,hardware,11,5*n+15,ink,n-3);
        }
        return true;
    }
    void EndNext(){gauge.Dispose();SaveTraffic();}
}
