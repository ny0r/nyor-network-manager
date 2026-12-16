using System;
using System.Linq;
using System.Windows.Forms;
class UiTests {
    [STAThread] static void Main(){
        Application.EnableVisualStyles();
        var f=new Dashboard(false);
        f.Show();Application.DoEvents();
        var keys=f.Controls.OfType<Button>().ToDictionary(b=>b.Text);
        keys["Overview"].PerformClick();
        var monitor=f.Controls.OfType<Panel>().Single(p=>p.Controls.OfType<Button>().Any(b=>b.Text=="Cloudflare"));
        var pick=monitor.Controls.OfType<Button>().ToDictionary(b=>b.Text);
        var probe=typeof(Dashboard).GetMethod("UpdateHealth",System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Instance);
        monitor.Controls.OfType<CheckBox>().Single().Checked=false;
        for(int k=0;k<60;k++)probe.Invoke(f,new object[]{new int[]{0,k==10?-1:11,15}});
        foreach(string label in new[]{"Router","Google","Cloudflare"})pick[label].PerformClick();
        Application.DoEvents();
        keys["Diagnostics"].PerformClick();
        var diag=f.Controls.OfType<Panel>().Single(p=>p.Visible&&p.Controls.OfType<Button>().Any(b=>b.Text=="Start test"));
        diag.Controls.OfType<Button>().First(b=>b.Text=="Start test").PerformClick();
        var load=typeof(Dashboard).GetMethod("TestLoad",System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Instance);
        for(int k=0;k<20;k++)load.Invoke(f,new object[]{k<10?12:42,k<10?0.0:60.0});
        if(!diag.Controls.OfType<Label>().Any(l=>l.Text.Contains("Change +30")))throw new Exception("load test");
        keys["Appearance"].PerformClick();
        var appearance=f.Controls.OfType<Panel>().First(p=>p.Controls.OfType<CheckBox>().Any(c=>c.Text=="Click through"));
        foreach(var c in appearance.Controls.OfType<CheckBox>()){c.Checked=true;c.Checked=false;}
        keys["Settings"].PerformClick();
        var settings=f.Controls.OfType<Panel>().Single(p=>p.Visible&&p.Controls.OfType<TextBox>().Any());
        var search=settings.Controls.OfType<TextBox>().Single();
        search.Text="opacity";
        if(settings.Controls.OfType<ListBox>().Single().Items.Count!=1)throw new Exception("settings search");
        search.Text="";
        var layout=settings.Controls.OfType<NumericUpDown>().Single(c=>c.Maximum==2);
        for(int j=0;j<3;j++){
            layout.Value=j;keys["Overlay"].PerformClick();Application.DoEvents();keys["Overlay"].PerformClick();
        }
        layout.Value=0;
        keys["‹"].PerformClick();keys["‹"].PerformClick();
        string csv=System.IO.Path.GetTempFileName();
        try{
            System.IO.File.WriteAllText(csv,"Application,MsBetweenPresents\napp,20\napp,20\napp,20\n");
            if(Dashboard.Fps(csv)!="50")throw new Exception("FPS timing");
        }finally{System.IO.File.Delete(csv);}
        keys["Bandwidth"].PerformClick();
        var panel=f.Controls.OfType<Panel>().Single(p=>p.Visible&&p.Controls.OfType<CheckBox>().Count()==3);
        var adapt=panel.Controls.OfType<CheckBox>().Single(c=>c.Text=="Adjust target with ping");
        if(adapt.Enabled)throw new Exception("Adaptive mode needs a connected setup");
        panel.Controls.OfType<Button>().Single(b=>b.Text=="Reset samples").PerformClick();
        keys["Gaming and files"].PerformClick();
        if(monitor.Visible || !f.Controls.OfType<Label>().Any(l=>l.Text==ProbeStats.Percent(1,60)))throw new Exception("loss");
        keys["Gaming"].PerformClick();
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("20 Mbps limit")))throw new Exception("gaming");
        System.Threading.Thread.Sleep(1100);
        keys["Normal"].PerformClick();
        keys["Analytics"].PerformClick();
        var analytics=f.Controls.OfType<Panel>().First(p=>p.Controls.OfType<Button>().Any(b=>b.Text=="Export CSV"));
        foreach(var b in analytics.Controls.OfType<Button>().Where(b=>b.Text.Contains("days")||b.Text=="Today"))b.PerformClick();
        if(analytics.Controls.OfType<ListBox>().Single().Items.Count==0)throw new Exception("analytics");
        keys["History"].PerformClick();
        if(!f.Controls.OfType<Panel>().Where(p=>p.Visible).SelectMany(p=>p.Controls.OfType<ListBox>()).Any(l=>l.Items.Count>0))throw new Exception("history");
        keys["Overlay"].PerformClick();Application.DoEvents();
        if(!Application.OpenForms.Cast<Form>().Any(t=>t!=f&&t.TopMost))throw new Exception("overlay");
        keys["Overlay"].PerformClick();
        keys["Gaming and files"].PerformClick();
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("No limit")))throw new Exception("restore");
        keys["Auto"].PerformClick();
        var input=f.Controls.OfType<TextBox>().First(t=>t.Text.Contains("dnplayer"));
        input.Text=System.Diagnostics.Process.GetCurrentProcess().ProcessName;
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("20 Mbps limit")))throw new Exception("auto");
        keys["Profiles"].PerformClick();
        var profiles=f.Controls.OfType<Panel>().Single(p=>p.Controls.OfType<ComboBox>().Count()==1);
        profiles.Controls.OfType<ComboBox>().Single().Text=input.Text;
        profiles.Controls.OfType<NumericUpDown>().Single().Value=7;
        profiles.Controls.OfType<Button>().Single(b=>b.Text=="Save profile").PerformClick();
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("7 Mbps limit")))throw new Exception("profile rate");
        profiles.Controls.OfType<Button>().Single(b=>b.Text=="Remove").PerformClick();
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("20 Mbps limit")))throw new Exception("default rate");
        if(!Bridge.Valid(new[]{"Chrome","1","2","3"})||Bridge.Valid(new[]{"../bad","1","2","3"}))throw new Exception("host");
        input.Text="nonexistent_process_untitled";
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("No limit")))throw new Exception("auto restore");
        keys["Gaming and files"].PerformClick();
        foreach(var page in new[]{"Profiles","Bandwidth","Updates","Alerts","Appearance","Analytics","Diagnostics","Overview"}){keys[page].PerformClick();Application.DoEvents();}
        if(!monitor.Visible)throw new Exception("page navigation");
        f.ClientSize=new System.Drawing.Size(820,650);
        Application.DoEvents();
        foreach(string graph in new[]{"Ping","Jitter","Loss"})pick[graph].PerformClick();
        f.ClientSize=new System.Drawing.Size(1080,760);
        Application.DoEvents();
        keys["Compact"].PerformClick();
        if(f.Visible||Application.OpenForms.Count<2)throw new Exception("mini");
        Application.OpenForms.Cast<Form>().First(t=>t!=f).Close();
        if(!f.Visible)throw new Exception("restore from mini");
        Action stress=delegate{
            for(int j=0;j<10;j++){
                foreach(string page in new[]{"Automation","Analytics","Diagnostics","Tools","Settings","Overview"})keys[page].PerformClick();
                keys["Overlay"].PerformClick();keys["Overlay"].PerformClick();
            }
            Application.DoEvents();GC.Collect();GC.WaitForPendingFinalizers();GC.Collect();
        };
        stress();
        long initial=GC.GetTotalMemory(true);
        int handles=System.Diagnostics.Process.GetCurrentProcess().HandleCount;
        stress();
        long growth=GC.GetTotalMemory(true)-initial;
        int delta=System.Diagnostics.Process.GetCurrentProcess().HandleCount-handles;
        Console.WriteLine("Stress memory delta "+growth+" bytes, handle delta "+delta);
        if(growth>8000000||delta>100||Application.OpenForms.Count!=1)throw new Exception("Window resource growth");
        keys["Exit"].PerformClick();
        Console.WriteLine("OK   UI modes, current process trigger, restoration, exit");
    }
}
