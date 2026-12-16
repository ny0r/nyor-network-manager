using System.Windows.Forms;

partial class Dashboard {
    void SetupUpdates(Panel p){
        Caption(p,"Security review",0,23);
        Caption(p,"1.7.1   /   Source review only",60,18);
        Caption(p,"Downloads and update installation are suspended after a Defender report on the 1.7.0 archive.",108);
        Caption(p,"Keep quarantined items isolated. Do not restore them or add an antivirus exception.",145);
        Caption(p,"This build has no remote update client. It cannot download or launch a replacement executable.",195);
    }
}
