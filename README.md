# NYOR Network Manager 1.2.1

A portable Windows 11 desktop monitor for comparing router and internet latency during a game.

[Download the Windows ZIP](https://github.com/ny0r/nyor-network-manager/raw/main/downloads/NYOR-Network-Manager-v1.2.1.zip) · [SHA-256](downloads/SHA256.txt)

![Network health dashboard with simulated probe data](preview.png)

*Preview uses simulated data. The counters in your session start at zero.*

## Upgrade from 1.1 or 1.2

1. Finish any active download. Right-click the NYOR tray icon and choose **Exit**.
2. Extract the ZIP and replace **NYOR.exe** in the old folder. Keep a backup of the previous version. Use the same path if you enabled startup at sign-in.
3. Open the new executable as a standard user. Game names, speed limit, timeout and notification preferences carry over. The build is unsigned. Keep Windows security protections enabled.

## 1.2.1 startup repair

The 1.2 ZIP crashed on Windows loading the comparison counter. This build uses a fixed 60-round buffer and Microsoft .NET Framework reference assemblies. Opening NYOR again brings the running 1.2.1 instance back from the tray. A managed startup exception now displays a message and attempts to write a local log at `%LOCALAPPDATA%\NYOR\startup.log`. Keep logs private.

[Windows launch checks](https://github.com/ny0r/nyor-network-manager/actions/workflows/windows.yml) verify both checksums, start the packaged executable, check for a responsive dashboard, exercise a second launch, and rebuild and test the source.

## What changed

- Select a target card for five-minute loss, latency and jitter charts. Amber points indicate missed replies. Jitter shows mean absolute variation between consecutive successful samples in the last 60 probes.
- Compare the last 60 valid probes, the previous five minutes and the current session. The paired counter tracks rounds where both internet targets missed a reply while the router responded. It excludes local probe errors and retains 60 comparable rounds.
- Switch to **Compact** for an always-on-top readout of the selected target, PC traffic and mode. Drag the title bar to move it. Double-click inside the window or close it to return.
- Resize the main window or cycle the color button through mint, sky, violet and peach. The accent is saved automatically. The Windows title bar requests dark mode when supported.
- Router detection uses the first active wired or Wi-Fi IPv4 gateway found at launch. Check the address on the card, especially on machines with multiple adapters. Restart NYOR after changing networks.

**Watch** means a recent miss. **Unstable** indicates three consecutive misses or at least three misses at 5% or more after 20 probes. The alert clears when one or fewer misses remain. Each target has a five-minute notification cooldown. Ping responses alone cannot establish where a connection problem originates or how much game traffic was lost.

## Gaming and files

Auto uses the configured process names, including LDPlayer. Gaming forces the chosen cap and Normal removes it. Use **Save** to retain settings. The limiter only applies to direct HTTPS downloads initiated in NYOR. It does not control Steam, browser downloads, Windows Update or the router. Closing the window hides it to the tray. Exit stops monitoring and cancels the current download.

## Privacy and build

NYOR sends ICMP probes to your gateway, 1.1.1.1 and 8.8.8.8 about once per second, including while minimized. Timeout defaults to 850 ms. Game detection reads process names locally. No telemetry. Settings live under %LOCALAPPDATA%\NYOR. Optional startup uses the current user's Run key. Managed downloads contact the supplied URL and HTTPS redirects.

Run **src/build.cmd** on Windows 11 x64 with .NET Framework 4.8 and an interactive desktop. It builds NYOR.exe and runs the engine and UI checks. Use a clean test profile for default-value tests. The packaged build uses the Microsoft .NET Framework 4.8 reference assemblies. The workflow tests launch on Windows Server. Check appearance, tray integration, live probes and downloads on your Windows 11 PC.
