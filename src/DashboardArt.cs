using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;

// Pure renderer. No network, process, registry or file access.
internal sealed class DashboardArt {
    public static readonly Color Canvas=C(7,7,15),Rail=C(13,13,24),Panel=C(15,15,27),Border=C(33,33,48),
        White=C(246,246,252),Muted=C(165,165,187),Lavender=C(194,181,255),Teal=C(62,213,191),Gold=C(250,184,98),Rose=C(244,113,150);
    static Color C(int r,int g,int b){return Color.FromArgb(r,g,b);}
    public Color Accent=Lavender;
    public string Router,Mode,Session,Delay,Jitter,Loss,Missed;
    public int[] Quality;
    public float[] Down,Up,Ping;
    public double[] Rates;
    public string Family="Segoe UI";
    Graphics g;
    static GraphicsPath Round(float x,float y,float w,float h,int r){
        var p=new GraphicsPath();int d=r*2;
        p.AddArc(x,y,d,d,180,90);p.AddArc(x+w-d,y,d,d,270,90);
        p.AddArc(x+w-d,y+h-d,d,d,0,90);p.AddArc(x,y+h-d,d,d,90,90);p.CloseFigure();return p;
    }
    void Box(float x,float y,float w,float h,Color fill,int r=7,bool outline=false){
        using(var p=Round(x,y,w,h,r))using(var b=new SolidBrush(fill)){
            g.FillPath(b,p);if(outline)using(var pen=new Pen(Border))g.DrawPath(pen,p);
        }
    }
    void Label(string s,float x,float y,float w,Color color,int size=13,bool bold=false,bool right=false){
        using(var font=new Font(Family,size,bold?FontStyle.Bold:FontStyle.Regular,GraphicsUnit.Pixel))
        using(var brush=new SolidBrush(color))using(var fmt=new StringFormat{Alignment=right?StringAlignment.Far:StringAlignment.Near,Trimming=StringTrimming.EllipsisCharacter,FormatFlags=StringFormatFlags.NoWrap})
            g.DrawString(s,font,brush,new RectangleF(x,y,w,size+9),fmt);
    }
    void Rule(int x,int y,int w){using(var p=new Pen(Border))g.DrawLine(p,x,y,x+w,y);}
    void Card(int x,int y,int w,int h,string title){
        Box(x,y,w,h,Panel,10,true);Label(title,x+16,y+13,w-30,White,15,true);Rule(x+16,y+43,w-32);
    }
    void Chart(int x,int y,int w,int h,string name,float[] a,Color color,string unit,bool bars){
        Card(x,y,w,h,name);
        int end=a.Length-1;
        Label(end<0||a[end]<0?"—":a[end].ToString(unit=="ms"?"0":"0.0")+" "+unit,x+w-162,y+13,145,color,14,true,true);
        float max=Math.Max(1,a.DefaultIfEmpty(0).Max()*1.14f);
        int bottom=y+h-28,top=y+56,span=bottom-top;
        for(int i=0;i<3;i++)Rule(x+16,top+span*i/2,w-32);
        Label("60 samples",x+15,bottom+6,120,Muted,11);Label("Now",x+w-80,bottom+6,63,Muted,11,false,true);
        if(end<0){Label("Collecting samples…",x+18,top+4,w-40,Muted);return;}
        float dx=(w-40)/59f;
        if(bars){
            for(int j=end,k=0;j>=0;j-=3,k++){
                float n=a.Skip(Math.Max(0,j-2)).Take(Math.Min(j+1,3)).Average();
                float bh=Math.Max(2,span*n/max),bw=dx*1.7f;
                Box(x+w-20-bw-3*k*dx,bottom-bh,bw,bh,n>0?color:Border,bh>=6?3:1);
            }
            return;
        }
        using(var pen=new Pen(color,1.6f){LineJoin=LineJoin.Round})
        using(var brush=new LinearGradientBrush(new Rectangle(x,top,w,span),Color.FromArgb(64,color),Color.FromArgb(1,color),90f)){
            int start=0;
            while(start<=end){
                if(a[start]<0){start++;continue;}
                int last=start;
                while(last<end&&a[last+1]>=0)last++;
                var points=Enumerable.Range(start,last-start+1).Select(i=>new PointF(x+w-20-(end-i)*dx,bottom-span*a[i]/max)).ToArray();
                if(points.Length>1){
                    g.FillPolygon(brush,points.Concat(new[]{new PointF(points.Last().X,bottom),new PointF(points[0].X,bottom)}).ToArray());
                    g.DrawLines(pen,points);
                }
                if(last==end)using(var b=new SolidBrush(color))g.FillEllipse(b,points.Last().X-3,points.Last().Y-3,6,6);
                start=last+1;
            }
        }
    }
    public static void Nav(Graphics g,int width,int height,bool active,Color accent){
        g.Clear(Rail);if(!active)return;
        var rect=new Rectangle(1,1,width-2,height-2);
        using(var path=Round(1,1,width-2,height-2,6))
        using(var brush=new LinearGradientBrush(rect,C(25,24,42),Color.FromArgb(104,accent),0f))
        using(var edge=new Pen(accent,3)){g.FillPath(brush,path);g.DrawLine(edge,width-3,7,width-3,height-7);}
    }
    public int Hit(int x,int y,int width,int height){
        int w=width-40,top=Math.Max(206,height*36/100),left=w*31/100;
        if(y<top)return x<left+25?6:0;
        if(y<top+12+(height-top-32)/2)return x<width/2?0:1;
        return x<width/2?3:1;
    }
    public void Paint(Graphics draw,int width,int height){
        if(width<640||height<480)return;
        g=draw;g.Clear(Canvas);g.SmoothingMode=SmoothingMode.AntiAlias;
        int w=width-40,top=Math.Max(206,height*36/100),left=w*31/100,x=32+left,rw=w-left-12;
        int row=(top-12)/2,split=(w-12)/2,mid=top+12,hh=(height-mid-20)/2,low=mid+hh+12;
        Card(20,0,left,top,"Local gateway");
        Label(Router,35,54,left-28,White,24,true);Label("Router IPv4",36,89,left-30,Muted,12);
        Rule(36,top-68,left-32);Label("Session",35,top-55,81,Muted,12);Label(Session,112,top-55,left-89,White,12,true,true);
        Label("Mode",35,top-31,82,Muted,12);Label(Mode,100,top-31,left-77,Accent,12,true,true);
        Card(x,0,rw,row,"Cloudflare");Label("1.1.1.1",x+rw-122,14,105,Muted,12,false,true);
        string[] keys={"Latency","Jitter","Loss · 60","Session misses"},data={Delay,Jitter,Loss,Missed};
        for(int k=0;k<4;k++){
            int pos=x+15+k*(rw-20)/4;
            Label(keys[k],pos,48,rw/4-8,Muted,12);Label(data[k],pos,65,rw/4-9,White,15,true);
        }
        int y=row+12;
        Card(x,y,rw,top-y,"Connection quality");Label("Score / 100",x+rw-142,y+14,125,Muted,12,false,true);
        var colors=new[]{Accent,Teal,Gold,Rose};
        for(int i=0;i<3;i++){
            int pos=x+17+i*(rw-23)/3,cy=y+44+(top-y-44)/2;
            using(var p=new Pen(Border,3))g.DrawEllipse(p,pos,cy-18,36,36);
            if(Quality[i]>0)using(var p=new Pen(colors[i],3))g.DrawArc(p,pos,cy-18,36,36,-90,Quality[i]*3.6f);
            Label(Quality[i]<0?"–":Quality[i].ToString(),pos+(Quality[i]==100?6:10),cy-8,33,White,12,true);
            Label(new[]{"Router","Cloudflare","Google"}[i],pos+46,cy-9,rw/3-57,White,13,true);
        }
        Chart(20,mid,split,hh,"Latency",Ping,Accent,"ms",false);
        Chart(32+split,mid,w-split-12,hh,"Download",Down,Teal,"Mbps",false);
        Card(20,low,split,hh,"Tracked downloads");
        Label("Mbps",split-107,low+14,110,Muted,12,false,true);
        double highest=Math.Max(1,Rates.Max());
        for(int i=0;i<3;i++){
            int cy=low+46+(2*i+1)*(hh-48)/6;
            Label(new[]{"NYOR","Brave","Chrome"}[i],35,cy-9,74,Muted,13);
            Box(112,cy-4,split-165,8,Border,4);
            if(Rates[i]>0)Box(112,cy-4,Math.Max(6,(float)((split-165)*Rates[i]/highest)),8,colors[i],3);
            Label(Rates[i]<0?"—":Rates[i].ToString("0.0"),split-61,cy-9,64,White,13,true,true);
        }
        Chart(32+split,low,w-split-12,hh,"Upload",Up,Teal,"Mbps",true);
        g=null;
    }
}
