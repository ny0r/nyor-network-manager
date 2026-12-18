# NYOR for Windows · Rust source preview

![Rust dashboard rendered offline with sample data](dashboard.png)

The distribution hold in [SECURITY.md](../SECURITY.md) remains in effect. The Rust project has no dependency on the old executable or its updater. Changing languages does not resolve the original alert.

| Workspace | Current scope |
| --- | --- |
| Dashboard | Collapsible sidebar, three scores, latency, traffic and transfer status |
| Network health | Concurrent Windows ICMP probes of the router, Cloudflare and Google, recent 60 samples, five minutes and session counts |
| Gaming & files | LDPlayer defaults, editable process list, Auto, Gaming and Normal, one managed HTTPS transfer with pause, resume and cancellation |
| History | Up to 200 recent events in memory |
| Settings | Private router IPv4, timeout and network interface selection for this session |

The initial router is 192.168.110.1. All interfaces may count VPN traffic twice. Select a specific interface if needed. Probe errors are separate from timeouts. Jitter compares adjacent successful replies. Scores use the previous loss, delay and jitter formula after ten valid probes. They are estimates of ICMP quality.

Game detection checks local process names. The default 20 Mbps cap is a pacing target for a NYOR file only. No router settings, system traffic, other apps or browser transfers are changed. Pauses and cancellation take effect between reads. File extension restrictions do not verify content. Direct links only, HTTPS with platform certificate checks, no redirects or automatic opening. The destination requires NTFS streams and hard links. Closing during a transfer can leave a partial file.

No automatic migration, persistent profiles, overlay, tray integration, FPS tools, browser host, autorun or self-update in this alpha. Prior settings and history remain untouched. The root preview image is the C# design reference.

### Verification

Use a Windows development environment with Rust and MSVC. CI runs cargo fmt --check, cargo test --locked and cargo check --locked --bin nyor. The layout fixture uses synthetic data and no live network workers. Cross-platform logic can also be checked with cargo test --locked --lib. Windows desktop interaction, actual network latency, file transfer throughput and Defender clearance remain separate checks before release.
