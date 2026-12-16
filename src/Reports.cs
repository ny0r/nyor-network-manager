using System;
using System.Collections.Generic;
using System.Linq;
using System.IO;
using System.Windows.Forms;
using System.Drawing;
using System.Diagnostics;
using System.Globalization;

public sealed class LinkCheck {
    public int Failed,Good,High;
    public bool Offline;
    public string Observe(int[] a,int threshold){
        bool any=a[1]>=0||a[2]>=0;
        Failed=a[1]==-1&&a[2]==-1?Failed+1:0;
        Good=any?Good+1:0;
        High=a[1]>=threshold?High+1:0;
        if(Failed>=3)Offline=true;
        if(Good>=2)Offline=false;
        if(a[0]==-1&&!any)return "Router and internet probes missed. Check Ethernet, Wi-Fi and router power.";
        if(Offline)return "Internet probes unavailable. Check another device and your provider’s connection.";
        if(a[0]<0)return "Router probe unavailable. Check the gateway address before comparing paths.";
        if(a[0]>20)return "Router delay is elevated. Check the local link and other device activity.";
        if(a[1]==-2||a[2]==-2)return "Local probe error. Check the adapter and try again.";
        if(!any)return "Both internet targets missed. Router replied. Wait for repeat samples.";
        if(a[1]<0||a[2]<0)return "One target missed. Compare both internet paths before changing settings.";
        if(High>=3)return "Sustained high ping. Pause background transfers and compare again.";
        return "Router and both internet targets replied.";
    }
    public static int Score(ProbeStats p){
        if(p.Warming||p.Last==-2)return -1;
        var data=p.Recent.Data.Where(x=>x>=0);
        if(!data.Any())return 0;
        return Math.Max(0,100-(int)Math.Round(p.Recent.Loss*3+Math.Max(0,data.Average()-30)*.35+Math.Max(0,p.Recent.Jitter)));
    }
}
public sealed class MatchLog {
    public DateTime At;
    public string Name;
    public long Seconds,Sent,Lost,Sum,Changes,Pairs,Down,Up,Peak,Spikes;
    public string Save(){
        return string.Join("|",new[]{At.Ticks.ToString(),Name.Replace("|"," "),Seconds.ToString(),Sent.ToString(),Lost.ToString(),Sum.ToString(),Changes.ToString(),Pairs.ToString(),Down.ToString(),Up.ToString(),Peak.ToString(),Spikes.ToString()});
    }
    public static MatchLog Read(string row){
        try{
            var a=row.Split('|');if(a.Length!=12)return null;
            var n=a.Skip(2).Select(long.Parse).ToArray();
            if(n.Any(x=>x<0||x>1000000000000000L)||n[2]>n[1])return null;
            return new MatchLog{At=new DateTime(long.Parse(a[0])),Name=a[1],Seconds=n[0],Sent=n[1],Lost=n[2],Sum=n[3],Changes=n[4],Pairs=n[5],Down=n[6],Up=n[7],Peak=n[8],Spikes=n[9]};
        }catch{return null;}
    }
    public static string Avg(long n,long d){return d==0?"—":((double)n/d).ToString("0.0",CultureInfo.InvariantCulture);}
    public string Csv(){
        var safe=Name.TrimStart();
        if(safe.Length>0&&"=+-@".Contains(safe[0]))safe="'"+safe;
        return At.ToString("yyyy-MM-dd HH:mm:ss",CultureInfo.InvariantCulture)+",\""+safe.Replace("\"","\"\"")+"\","+Seconds+","+Sent+","+Lost+","+Avg(Sum,Sent-Lost)+","+Avg(Changes,Pairs)+","+Peak+","+Spikes+","+Down+","+Up;
    }
}
partial class Dashboard {
    LinkCheck health=new LinkCheck();
    Label score,advice,loadInfo,rank,pcSpeed;
    double[] appRates=new double[3];
    List<Color> strip=new List<Color>();
    Panel timeline;
    int loadStage,congested;
    List<int> baseline=new List<int>(),loaded=new List<int>();
    long lastAlertTime=-120000;
    Button testBtn;
    void SetupInsights(Panel p){
        Caption(p,"Connection diagnostics",0,22);
        score=Caption(p,"Sampling…",42,17);
        advice=Caption(p,"Waiting for the first replies",77);
        timeline=new Panel{BackColor=card};
        timeline.SetBounds(28,120,p.Width-56,18);p.Controls.Add(timeline);
        timeline.Anchor=AnchorStyles.Top|AnchorStyles.Left|AnchorStyles.Right;
        timeline.Paint+=(o,e)=>{
            float dx=timeline.Width/60f;
            for(int i=0;i<strip.Count;i++)using(var b=new SolidBrush(strip[i]))e.Graphics.FillRectangle(b,(60-strip.Count+i)*dx,1,dx-2,16);
        };
        Caption(p,"Last 60 rounds     •     Green = replies     Amber = delay or miss     Red = unreachable     Gray = error",141,13);
        Caption(p,"Bufferbloat check",185,19);
        loadInfo=Caption(p,"Stop other transfers. After 10 idle replies, start a sustained speed test or download.",230,14);
        testBtn=ActionAt(p,"Start test",26,267,155,delegate{
            if(loadStage!=0){EndTest("Cancelled. No settings changed.");return;}
            baseline.Clear();loaded.Clear();loadStage=1;testBtn.Text="Cancel test";loadInfo.Text="Collecting idle latency…";
        });
        Caption(p,"Tracked downloads",324,19);
        rank=Caption(p,"Waiting for rates",365);
        pcSpeed=Caption(p,"",400);
        ActionAt(p,"Resource Monitor",26,452,175,delegate{
            try{Process.Start(Path.Combine(Environment.SystemDirectory,"resmon.exe"));}catch(Exception e){Warn(e.Message);}
        });
        var label=TextAt("Open Network for send and receive rates by process.",223,452,545,34,muted,14);p.Controls.Add(label);
    }
    void EndTest(string s){loadStage=0;testBtn.Text="Start test";loadInfo.Text=s;}
    void TestLoad(int ms,double speed){
        if(loadStage==0)return;
        if(ms<0){loadInfo.Text="Waiting for a successful Cloudflare reply.";return;}
        if(loadStage==1){
            if(speed>=1){baseline.Clear();loadInfo.Text="Pause transfers. Idle sampling requires under 1 Mbps.";return;}
            baseline.Add(ms);loadInfo.Text="Idle     "+baseline.Count+" / 10";
            if(baseline.Count>=10){loadStage=2;loadInfo.Text="Start a speed test now. Keep the connection busy for 10 replies.";}
        }else{
            if(speed<5){loadInfo.Text="Waiting for traffic above 5 Mbps. Saturate your connection for a useful comparison.";return;}
            loaded.Add(ms);loadInfo.Text="Under load     "+loaded.Count+" / 10";
            if(loaded.Count>=10){
                double delta=loaded.Average()-baseline.Average();
                EndTest("Idle "+baseline.Average().ToString("0.0")+" ms     Loaded "+loaded.Average().ToString("0.0")+" ms     Change "+delta.ToString("+0.0;-0.0;0")+" ms     "+(delta>25?"Try a lower download target.":"Repeat at peak load."));
            }
        }
    }
    void Diagnose(int[] a){
        bool before=health.Offline;
        int threshold=Get("ping",80);
        string note=health.Observe(a,threshold);
        double rx=down.LastOrDefault(),tx=up.LastOrDefault();
        TestLoad(a[1],Math.Max(rx,tx));
        bool slow=a.Any(x=>x>=threshold)||a[0]>20||probes[1].Spike;
        strip.Add(a.Contains(-2)?muted:health.Offline?red:slow||a.Contains(-1)?amber:Color.MediumSeaGreen);
        if(strip.Count>60)strip.RemoveAt(0);
        if(health.Offline!=before)Notice("netAlert",health.Offline?"Both internet probes stopped replying.":"Internet replies restored.");
        congested=slow&&rx+tx>=5?congested+1:0;
        if(session.ElapsedMilliseconds-lastAlertTime>=60000){
            if(congested>=3&&On("busyAlert")){Notice("busyAlert","Possible congestion during PC traffic.");lastAlertTime=session.ElapsedMilliseconds;}
            else if(health.High>=3&&On("pingAlert")){Notice("pingAlert","High Cloudflare ping    "+a[1]+" ms");lastAlertTime=session.ElapsedMilliseconds;}
        }
        if(current!=6||!Visible)return;
        int q=LinkCheck.Score(probes[1]);
        score.Text="Cloudflare quality    "+(q<0?"Sampling":q+" / 100")+"      •      "+(health.Offline?"Internet probes unavailable":"Last 60 probes");
        score.ForeColor=q<0?muted:q>=85?mint:q>=60?amber:red;
        advice.Text=note;timeline.Invalidate();
        string[] names={"NYOR","Brave","Chrome"};
        rank.Text=string.Join("       ",Enumerable.Range(0,3).OrderByDescending(i=>appRates[i]).Select(i=>names[i]+"   "+appRates[i].ToString("0.00")+" Mbps"));
        pcSpeed.Text="PC     ↓ "+values[0].Text+"      ↑ "+values[1].Text+"      "+(rx>appRates.Sum()+3?"Additional traffic detected":"");
    }
    List<MatchLog> records=new List<MatchLog>();
    long gameRx,gameTx,variation,pairs;
    int priorPing=-1,period=7;
    Label totals,usage,hours,delta;
    ListBox report;
    Button[] ranges=new Button[3];
    void RecordGame(){
        records.Insert(0,new MatchLog{At=began,Name=activeGame,Seconds=(long)gameClock.Elapsed.TotalSeconds,Sent=attempts,Lost=misses,Sum=latency,Changes=variation,Pairs=pairs,Down=gameRx,Up=gameTx,Peak=peak,Spikes=spikes});
        if(records.Count>1000)records.RemoveAt(1000);
        try{SafeWrite(Local("metrics.txt"),records.Select(r=>r.Save()));}catch(Exception e){lastNote=e.Message;}
        ShowReport();
    }
    void SetupReports(Panel p){
        Caption(p,"Gaming analytics",0,22);
        try{if(File.Exists(Local("metrics.txt")))records=File.ReadLines(Local("metrics.txt")).Select(MatchLog.Read).Where(r=>r!=null).Take(1000).ToList();}catch(Exception e){lastNote=e.Message;}
        int[] days={1,7,30};
        for(int i=0;i<3;i++){
            int j=i;
            ranges[i]=ActionAt(p,new[]{"Today","7 days","30 days"}[i],26+120*i,50,112,delegate{period=days[j];ShowReport();});
        }
        ActionAt(p,"Export CSV",406,50,145,ExportReport);
        totals=Caption(p,"",105,16);usage=Caption(p,"",142);hours=Caption(p,"",177);
        Caption(p,"Recent sessions     /     Select two to compare",220,18);
        report=new ListBox{BackColor=card,ForeColor=ink,BorderStyle=BorderStyle.None,Font=Face(15),SelectionMode=SelectionMode.MultiSimple,HorizontalScrollbar=true};
        report.SetBounds(28,263,p.Width-56,p.Height-350);p.Controls.Add(report);
        report.Anchor=AnchorStyles.Top|AnchorStyles.Left|AnchorStyles.Bottom|AnchorStyles.Right;
        delta=Caption(p,"",p.Height-76,14);delta.Anchor=AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right;
        report.SelectedIndexChanged+=delegate{
            var list=Filtered();
            if(report.SelectedIndices.Count!=2||report.SelectedIndices[1]>=list.Count){delta.Text="Cloudflare probes and PC traffic during sessions recorded since v1.6";return;}
            var a=list[report.SelectedIndices[0]];var b=list[report.SelectedIndices[1]];
            delta.Text="Newer vs older      Ping "+Mean(a)+" / "+Mean(b)+" ms      Peak "+a.Peak+" / "+b.Peak+" ms      Spikes "+a.Spikes+" / "+b.Spikes;
        };
        ShowReport();
    }
    string Mean(MatchLog r){return MatchLog.Avg(r.Sum,r.Sent-r.Lost);}
    List<MatchLog> Filtered(){return records.Where(r=>r.At>=DateTime.Today.AddDays(1-period)).ToList();}
    void ShowReport(){
        if(report==null)return;
        var list=Filtered();
        for(int i=0;i<3;i++)Style(ranges[i],period==new[]{1,7,30}[i]);
        long n=list.Sum(r=>r.Sent),lost=list.Sum(r=>r.Lost);
        totals.Text=list.Count+" sessions      Ping "+MatchLog.Avg(list.Sum(r=>r.Sum),n-lost)+" ms      Jitter "+MatchLog.Avg(list.Sum(r=>r.Changes),list.Sum(r=>r.Pairs))+" ms      Misses "+ProbeStats.Percent(lost,n);
        totals.ForeColor=mint;
        usage.Text="PC total      ↓ "+(list.Sum(r=>r.Down)/1e6).ToString("0.0")+" MB       ↑ "+(list.Sum(r=>r.Up)/1e6).ToString("0.0")+" MB      Play time "+(list.Sum(r=>r.Seconds)/60.0).ToString("0.0")+" min";
        var groups=list.Where(r=>r.Sent>r.Lost).GroupBy(r=>r.At.Hour).OrderBy(g=>(double)g.Sum(r=>r.Sum)/g.Sum(r=>r.Sent-r.Lost)).ToList();
        hours.Text=groups.Count<2?"Compare start hours after sessions in two different hours.":"Start hour by mean ping     Best "+groups.First().Key.ToString("00")+":00      Worst "+groups.Last().Key.ToString("00")+":00";
        report.BeginUpdate();report.Items.Clear();
        foreach(var r in list)report.Items.Add(r.At.ToString("MMM dd  HH:mm")+"     "+Mean(r)+" ms     "+r.Lost+"/"+r.Sent+" missed     "+r.Peak+" ms peak     "+r.Name);
        report.EndUpdate();delta.Text="Cloudflare probes and PC traffic during sessions recorded since v1.6";
    }
    void ExportReport(){
        using(var d=new SaveFileDialog{Filter="CSV|*.csv",FileName="NYOR-"+DateTime.Now.ToString("yyyyMMdd")+".csv"}){
            if(d.ShowDialog()!=DialogResult.OK)return;
            try{File.WriteAllLines(d.FileName,new[]{"Started,Game,Seconds,Sent,Missed,MeanMs,JitterMs,PeakMs,Spikes,PCDownBytes,PCUpBytes"}.Concat(Filtered().Select(r=>r.Csv())),System.Text.Encoding.UTF8);}
            catch(Exception e){Warn(e.Message);}
        }
    }
}
