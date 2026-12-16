using System;
using System.Collections.Generic;
using System.IO;
using System.Net;
using System.Linq;
using System.Diagnostics;
using System.Threading;

public class Mode {
    public static string Clean(string s) {
        s = s.Trim();
        return s.EndsWith(".exe",StringComparison.OrdinalIgnoreCase) ? s.Substring(0,s.Length-4) : s;
    }
    public static string Match(string list, IEnumerable<string> running) {
        var active=new HashSet<string>(running.Select(Clean),StringComparer.OrdinalIgnoreCase);
        return list.Split(',', ';').Select(Clean).FirstOrDefault(n=>n.Length>0 && active.Contains(n));
    }
    public static int Limit(int mode,string match,int cap) {
        return mode==1 || (mode==0 && match!=null) ? cap : 0;
    }
}
public class Samples {
    public List<int> Data=new List<int>();
    public void Add(int ms){Data.Add(ms);if(Data.Count>60)Data.RemoveAt(0);}
    public double Loss { get { return Data.Count==0 ? 0 : 100.0*Data.Count(v=>v<0)/Data.Count; } }
    public double Jitter { get {
        var d=Data.Zip(Data.Skip(1),(a,b)=>a<0||b<0 ? -1 : Math.Abs(a-b)).Where(v=>v>=0);
        return d.DefaultIfEmpty(-1).Average();
    }}
}
public class Transfer {
    [System.Runtime.InteropServices.DllImport("kernel32.dll",CharSet=System.Runtime.InteropServices.CharSet.Unicode,ExactSpelling=true,SetLastError=true)]
    static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string path,uint access,uint share,IntPtr security,uint disposition,uint flags,IntPtr template);
    static void MarkInternet(string path){
        using(var handle=CreateFileW(path+":Zone.Identifier",0x40000000,0,IntPtr.Zero,2,128,IntPtr.Zero)){
            if(handle.IsInvalid)throw new IOException("Cannot mark this download. Choose a local NTFS drive.");
            using(var stream=new FileStream(handle,FileAccess.Write)){
                byte[] zone=System.Text.Encoding.ASCII.GetBytes("[ZoneTransfer]\r\nZoneId=3\r\n");
                stream.Write(zone,0,zone.Length);
            }
        }
    }
    public volatile int Rate;
    public volatile bool Paused,Cancel;
    public volatile HttpWebRequest Request;
    public long Bytes,Total=-1;
    public static bool Valid(Uri u){return u!=null && u.IsAbsoluteUri && u.Scheme=="https" && u.UserInfo=="" && u.Host!="";}
    public void Stop(){Cancel=true;var r=Request;if(r!=null)r.Abort();}
    void Check(){if(Cancel)throw new OperationCanceledException();}
    public void Copy(Stream input,Stream output) {
        byte[] buf=new byte[16384];
        var clock=Stopwatch.StartNew();
        double due=0;
        while(true){
            Check();
            if(Paused){Thread.Sleep(60);continue;}
            int n=input.Read(buf,0,buf.Length);
            if(n==0)break;
            output.Write(buf,0,n);
            Interlocked.Add(ref Bytes,n);
            int cap=Rate;
            double now=clock.Elapsed.TotalMilliseconds;
            if(cap>0){
                due=Math.Max(now-15,due)+n*8.0/(cap*1000);
                while(Rate==cap && clock.Elapsed.TotalMilliseconds<due){
                    Check(); Thread.Sleep(2);
                }
            }else due=now;
        }
        Check();
    }
    public void Fetch(Uri uri,string dest) {
        string part=dest+"."+Guid.NewGuid().ToString("N")+".part";
        try {
            for(int i=0;i<=6;i++){
                if(!Valid(uri))throw new IOException("Only direct HTTPS links are supported.");
                Request=(HttpWebRequest)WebRequest.Create(uri);
                Request.AllowAutoRedirect=false;
                Request.Timeout=20000;Request.ReadWriteTimeout=30000;
                Request.UserAgent="NYOR/1.0";
                Check();
                using(var response=(HttpWebResponse)Request.GetResponse()){
                    int code=(int)response.StatusCode;
                    if(code>=300 && code<400 && response.Headers["Location"]!=null){
                        uri=new Uri(uri,response.Headers["Location"]);continue;
                    }
                    if(code!=200 || (response.ContentType??"").StartsWith("text/html",StringComparison.OrdinalIgnoreCase))
                        throw new IOException("Choose a direct file link, not a web page.");
                    Interlocked.Exchange(ref Total,response.ContentLength);
                    using(var src=response.GetResponseStream())
                    using(var dst=new FileStream(part,FileMode.CreateNew,FileAccess.Write,FileShare.None))
                        Copy(src,dst);
                    if(Total>=0 && Bytes!=Total)throw new IOException("Incomplete transfer.");
                    if(Environment.OSVersion.Platform==PlatformID.Win32NT)
                        MarkInternet(part);
                    Check();
                    File.Move(part,dest);
                    return;
                }
            }
            throw new IOException("Too many redirects.");
        } finally {Request=null;try{File.Delete(part);}catch(IOException){}}
    }
}

public class ProbeStats {
    public class Point {
        public long At;
        public int Ms;
        public double Rolling,Jitter;
        public bool Spike;
    }
    public readonly List<Point> History=new List<Point>();
    public readonly Samples Recent=new Samples();
    public long Sent, Received, Errors;
    public int Spikes,Peak;
    public bool Spike;
    public long LastSpike=-100000;
    public int SpikeMs;
    public bool Warming {get{return Recent.Data.Count<10;}}
    public string LivePercent {get{return Warming?"…":Percent(LiveLost,Recent.Data.Count);}}
    public long Lost {get{return Sent-Received;}}
    public int LiveLost {get{return Recent.Data.Count(x=>x<0);}}
    public int WindowLost {get{return History.Count(x=>x.Ms<0);}}
    public int Last=-2;
    public long LastAlert=-300000;
    public int Misses;
    public bool Alarm;
    public static string Percent(long lost,long count){
        return count==0?"—":(100.0*lost/count).ToString("0.0")+"%";
    }
    public string Health {
        get {
            if(Last==-2)return Errors>0?"Error":"Waiting";
            if(Alarm)return "Unstable";
            if(Last<0)return "Missed";
            if(LiveLost!=0)return "Watch";
            return Recent.Data.Count<10?"Sampling":"Clear";
        }
    }
    public bool Add(long now,int ms){
        History.RemoveAll(p=>now-p.At>=300000);
        Last=ms;Spike=false;
        if(ms>=0){
            Peak=Math.Max(Peak,ms);
            if(Recent.Data.Count>=10){
                var sorted=Recent.Data.Where(n=>n>=0).OrderBy(n=>n).ToArray();
                if(sorted.Length>=10){
                    int median=sorted[sorted.Length/2];
                    if(ms>=median+Math.Max(25,median/2)){
                        Spike=true;Spikes++;LastSpike=now;SpikeMs=ms;
                    }
                }
            }
        }
        if(ms==-2){Errors++;Misses=0;return false;}
        Sent++;
        if(ms>=0){Received++;Misses=0;}else Misses++;
        Recent.Add(ms);
        History.Add(new Point{At=now,Ms=ms,Rolling=Warming?-1:Recent.Loss,Jitter=Recent.Jitter,Spike=Spike});
        bool high=Misses>=3 || (Recent.Data.Count>=20 && LiveLost>=3 && Recent.Loss>=5);
        if(!high && LiveLost<=1)Alarm=false;
        if(high && !Alarm){
            Alarm=true;
            if(now-LastAlert>=300000){LastAlert=now;return true;}
        }
        return false;
    }
}

// Only compare probes launched in the same round. A local error is not a miss.
public class Comparison {
    readonly bool[] rounds=new bool[60];
    int next;
    public int Count {get;private set;}
    public int Both {get;private set;}
    public void Add(int[] ms){
        if(ms.Length!=3 || ms.Any(n=>n< -1))return;
        bool match=ms[0]>=0 && ms[1]==-1 && ms[2]==-1;
        if(rounds[next])Both--;
        rounds[next]=match;
        next=(next+1)%rounds.Length;
        if(Count<rounds.Length)Count++;
        if(match)Both++;
    }
}

// Integrate observed browser throughput above the target in seconds of budget.
// The native host only requests pauses. A stale reading cannot hold a download forever.
public class BrowserBudget {
    public double Debt;
    public bool Holding;
    public void Reset(){Debt=0;Holding=false;}
    public bool Step(double mbps,int target,double seconds){
        if(target<=0){Reset();return false;}
        Debt=Math.Max(0,Math.Min(30,Debt+(mbps/target-1)*Math.Min(3,Math.Max(0,seconds))));
        if(Debt>=4)Holding=true;
        if(Debt<=.1)Holding=false;
        return Holding;
    }
}

// Cloudflare replies classified by observed browser activity. Never infer game loss.
public sealed class PingPacing {
    readonly List<int> idle=new List<int>(),busy=new List<int>();
    public int Threshold=25;
    int elevated,stable,percent=100;
    public int Percent {get{return percent;}}
    public int IdleCount {get{return idle.Count;}}
    public int BusyCount {get{return busy.Count;}}
    static int Median(List<int> samples){
        if(samples.Count==0)return -1;
        var sorted=samples.OrderBy(x=>x).ToArray();
        return (sorted[(sorted.Length-1)/2]+sorted[sorted.Length/2])/2;
    }
    public int Idle {get{return Median(idle);}}
    public int Busy {get{return Median(busy);}}
    public int Target(int rate){return rate<=0?0:Math.Max(1,rate*percent/100);}
    public void Release(){percent=100;elevated=stable=0;}
    public void Clear(){idle.Clear();busy.Clear();Release();}
    public void Observe(int ms,bool downloading,bool paused,bool adapt){
        if(!adapt)Release();
        if(ms<0){elevated=stable=0;return;}
        if(!downloading&&paused)return;
        var samples=downloading?busy:idle;
        samples.Add(ms);if(samples.Count>60)samples.RemoveAt(0);
        if(!downloading){Release();return;}
        if(!adapt||idle.Count<10)return;
        int difference=ms-Idle;
        elevated=difference>=Threshold?elevated+1:0;
        stable=difference<=Math.Min(10,Threshold/2)?stable+1:0;
        if(elevated>=3){percent=Math.Max(25,percent-25);elevated=0;}
        if(stable>=8){percent=Math.Min(100,percent+25);stable=0;}
    }
}
