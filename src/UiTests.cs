using System;
using System.Linq;
using System.Windows.Forms;
class UiTests {
    [STAThread] static void Main(){
        Application.EnableVisualStyles();
        var f=new Dashboard(false);
        f.Show();Application.DoEvents();
        var keys=f.Controls.OfType<Button>().ToDictionary(b=>b.Text);
        var monitor=f.Controls.OfType<Panel>().Single(p=>p.Controls.Count>2);
        var pick=monitor.Controls.OfType<Button>().ToDictionary(b=>b.Text);
        var probe=typeof(Dashboard).GetMethod("UpdateHealth",System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Instance);
        monitor.Controls.OfType<CheckBox>().Single().Checked=false;
        for(int k=0;k<60;k++)probe.Invoke(f,new object[]{new int[]{0,k==10?-1:11,15}});
        foreach(string label in new[]{"Router","Google","Cloudflare"})pick[label].PerformClick();
        Application.DoEvents();
        keys["Gaming and files"].PerformClick();
        if(monitor.Visible || !f.Controls.OfType<Label>().Any(l=>l.Text==ProbeStats.Percent(1,60)))throw new Exception("loss");
        keys["Gaming"].PerformClick();
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("20 Mbps limit")))throw new Exception("gaming");
        keys["Normal"].PerformClick();
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("No limit")))throw new Exception("restore");
        keys["Auto"].PerformClick();
        var input=f.Controls.OfType<TextBox>().First(t=>t.Text.Contains("dnplayer"));
        input.Text=System.Diagnostics.Process.GetCurrentProcess().ProcessName;
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("20 Mbps limit")))throw new Exception("auto");
        input.Text="nonexistent_process_untitled";
        if(!f.Controls.OfType<Label>().Any(l=>l.Text.Contains("No limit")))throw new Exception("auto restore");
        keys["Gaming and files"].PerformClick();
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
        keys["Exit"].PerformClick();
        Console.WriteLine("OK   UI modes, current process trigger, restoration, exit");
    }
}
