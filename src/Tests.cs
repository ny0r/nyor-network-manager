using System;
using System.IO;
using System.Diagnostics;
using System.Threading;
using System.Threading.Tasks;
using System.Linq;
class Tests {
    static void Check(bool valid,string name){if(!valid)throw new Exception(name);Console.WriteLine("OK   "+name);}
    static void Main(){
        var adaptive=new PingPacing();
        for(int i=0;i<10;i++)adaptive.Observe(i==0?90:12,false,false,false);
        Check(adaptive.Idle==12,"Outlier-resistant idle baseline");
        foreach(int ms in new[]{55,55,-1,60,60})adaptive.Observe(ms,true,false,true);
        Check(adaptive.Target(20)==20&&adaptive.BusyCount==4,"Miss interrupts elevated samples");
        adaptive.Observe(61,true,false,true);
        Check(adaptive.Target(20)==15,"Three high samples reduce browser target");
        for(int i=0;i<15;i++)adaptive.Observe(70,true,false,true);
        Check(adaptive.Target(20)==5&&adaptive.Target(1)==1,"Adaptive floor");
        for(int i=0;i<24;i++){
            adaptive.Observe(12,true,false,true);adaptive.Observe(12,false,true,true);
        }
        Check(adaptive.Target(20)==20&&adaptive.IdleCount==10,"Recovery across pauses without baseline contamination");
        for(int i=0;i<100;i++)adaptive.Observe(80,true,false,false);
        Check(adaptive.BusyCount==60&&adaptive.Target(20)==20,"Bounded samples with adaptation off");
        adaptive.Clear();
        Check(adaptive.IdleCount==0&&adaptive.BusyCount==0,"Reset both windows");
        var pacing=new BrowserBudget();
        Check(!pacing.Step(10,20,2),"Slow transfer remains active");
        Check(pacing.Step(60,20,2)&&pacing.Step(0,20,2),"Above budget enters hold");
        Check(!pacing.Step(0,20,2),"Flow resumes after budget recovers");
        pacing.Step(900,1,1);pacing.Reset();
        Check(!pacing.Holding&&pacing.Debt==0,"Normal mode clears debt");
        var probe=new ProbeStats();
        probe.Add(0,12);probe.Add(1000,-1);
        Check(probe.History.Last().Rolling<0&&probe.LiveLost==1,"Suppress warm-up percentage, keep actual misses");
        for(int i=2;i<12;i++)probe.Add(i*1000,12);
        probe.Add(12000,67);
        Check(probe.Spike&&probe.Spikes==1&&probe.Peak==67,"Spike relative to recent median");
        probe.Add(13000,-2);
        Check(!probe.Spike&&probe.Spikes==1,"Local error is not a spike");
        var rounds=new Comparison();
        rounds.Add(new[]{0,-1,-1}); rounds.Add(new[]{-1,-1,-1});
        rounds.Add(new[]{0,-1,10}); rounds.Add(new[]{0,10,-1});
        rounds.Add(new[]{-2,-1,-1});
        Check(rounds.Both==1 && rounds.Count==4,"Same-round misses exclude router failures and local errors");
        for(int k=0;k<57;k++)rounds.Add(new[]{0,10,10});
        Check(rounds.Count==60 && rounds.Both==0,"Matched rounds expire");
        for(int i=0;i<121;i++)rounds.Add(new[]{0,-1,-1});
        Check(rounds.Count==60 && rounds.Both==60,"Overlapping misses across multiple wraps");
        for(int i=0;i<60;i++)rounds.Add(new[]{0,11,12});
        Check(rounds.Both==0 && rounds.Count==60,"Recovery after full window");
        var stats=new ProbeStats();
        Check(!stats.Add(0,-2) && stats.Sent==0 && stats.Errors==1,"Local errors excluded");
        stats.Add(1000,-1);
        for(int k=2;k<=60;k++)stats.Add(k*1000,11);
        Check(stats.Received==59 && stats.Lost==1 && stats.LiveLost==1 &&
            Math.Round(stats.Recent.Loss,1)==1.7 && stats.Health=="Watch","1 miss in 60 = 1.7 percent");
        stats.Add(61000,13);
        Check(stats.LiveLost==0 && stats.WindowLost==1 && stats.Sent==61,"Last 60 rolls independently");
        stats.Add(300999,14);
        Check(stats.WindowLost==1,"Inside time window");
        stats.Add(301000,14);
        Check(stats.WindowLost==0 && stats.Lost==1 && stats.Sent==63,"5-minute expiry preserves session");
        var warn=new ProbeStats();
        Check(!warn.Add(0,-1) && !warn.Add(1000,-1) && warn.Add(2000,-1) && !warn.Add(3000,-1),"Three misses alert once");
        for(int k=4;k<65;k++)warn.Add(1000*k,12);
        Check(!warn.Alarm && warn.Health=="Clear","Alert clears on recovery");
        warn.Add(66000,-1);warn.Add(67000,-1);
        Check(!warn.Add(68000,-1) && warn.Alarm,"Alert cooldown");
        var intermittent=new ProbeStats();
        bool fired=false;
        for(int k=0;k<60;k++)fired|=intermittent.Add(k*1000,k%20==0?-1:10);
        Check(fired && intermittent.Alarm && intermittent.LiveLost==3,"Intermittent missed replies");
        string g=Mode.Match("dnplayer.exe, Game","DNPLAYER,other".Split(','));
        Check(g=="dnplayer" && Mode.Match("Game",new[]{"GameLauncher"})==null,"Game matching");
        Check(Mode.Limit(0,g,20)==20 && Mode.Limit(0,null,20)==0,"Auto activation and restoration");
        Check(Mode.Limit(1,null,20)==20 && Mode.Limit(2,g,20)==0,"Manual overrides");
        var s=new Samples();foreach(int v in new[]{10,14,-1,16,22})s.Add(v);
        Check(s.Loss==20 && s.Jitter==5,"Latency variation and loss");
        for(int i=0;i<60;i++)s.Add(1);
        Check(s.Loss==0 && s.Jitter==0 && s.Data.Count==60,"Rolling window");
        Check(Transfer.Valid(new Uri("https://example.com/file")) && !Transfer.Valid(new Uri("http://example.com/file")) && !Transfer.Valid(new Uri("file:///a")) && !Transfer.Valid(new Uri("https://user@example.com")),"URL validation");
        byte[] data=new byte[2500000];new Random(10).NextBytes(data);
        var t=new Transfer{Rate=20};var output=new MemoryStream();
        var clock=Stopwatch.StartNew();t.Copy(new MemoryStream(data),output);
        double time=clock.Elapsed.TotalSeconds;
        Console.WriteLine("Measured "+20/time+" Mbps");
        Check(time>.95 && time<1.5 && data.SequenceEqual(output.ToArray()),"20 Mbps transfer and content");
        t=new Transfer{Rate=1,Paused=true};output=new MemoryStream();
        var task=Task.Run(()=>t.Copy(new MemoryStream(data),output));
        Thread.Sleep(120);Check(t.Bytes==0,"Pause");t.Paused=false;
        Check(SpinWait.SpinUntil(()=>Interlocked.Read(ref t.Bytes)>0,2000),"Resume");
        t.Rate=0;Check(task.Wait(1200)&&data.SequenceEqual(output.ToArray()),"Live restoration to unrestricted speed");
        t=new Transfer{Paused=true};t.Stop();
        try{t.Copy(new MemoryStream(data),Stream.Null);throw new Exception("Cancel failed");}catch(OperationCanceledException){Check(t.Bytes==0,"Cancel");}
    }
}
