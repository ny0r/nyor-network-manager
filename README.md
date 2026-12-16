# NYOR Network Manager 1.5.0

A portable Windows 11 desktop monitor for comparing router and internet latency during a game.

[Download the Windows ZIP](https://github.com/ny0r/nyor-network-manager/raw/main/downloads/NYOR-Network-Manager-v1.5.0.zip) · [SHA-256](downloads/SHA256.txt)

![Network health dashboard with simulated probe data](preview.png)

*Preview uses simulated data. The counters in your session start at zero.*

## Upgrade

Finish transfers, exit the previous tray instance, back up the old folder and extract the ZIP to a writable local folder. Start NYOR.exe with a normal Windows account. Re-enable sign-in startup if the executable moved. Existing preferences stay in %LOCALAPPDATA%\NYOR. The build is unsigned. Compare the ZIP SHA-256 before running. Startup exceptions are logged to startup.log in the preferences folder.

## Monitor

Choose a card and Loss, Ping or Jitter. The app remembers the chart and target at exit. Cycle through 12 dark palettes with the color button. Compact stays on top. Click inside to switch targets or double-click to restore. Closing the main window hides it to the tray.

Each second, ICMP probes check the first detected wired or wireless IPv4 gateway, Cloudflare and Google. Last 60 counts valid probes. The five-minute window uses elapsed time. Amber markers show missed replies. The paired counter only compares rounds with a router reply and valid internet probes. Misses alone cannot establish game packet loss. Check the router IP if you have multiple adapters.

## Profiles and downloads

Auto checks process names locally, including LDPlayer by default. In Profiles select a running process or enter its name and save the desired Mbps. The first matching profile alphabetically overrides the default limit. Removing a profile keeps any separate trigger in Gaming and files. Gaming forces the cap. Normal releases it. The current or last gaming session shows duration and Cloudflare response statistics until the next session or app exit.

The Mbps cap applies to direct HTTPS downloads started inside NYOR. PC traffic includes other processes. The Bandwidth page measures NYOR managed transfers and browser download byte changes sampled every two seconds. Short transfers can be missed. Only the latest reporting profile per browser is shown. Brave can report as Chrome when browser identification is disabled. Streaming, Steam and router settings are outside this control.

## Optional browser companion

1. Click Bandwidth then Register. NYOR registers its native messaging helper under HKCU for Chrome and Brave. The browser launches a separate copy of NYOR to exchange counters and a protection flag over standard I/O.
2. Open brave://extensions or chrome://extensions. Enable Developer mode, choose Load unpacked, then select the extracted extension folder. Keep this folder. Use one profile per browser.
3. Enable browser protection in Bandwidth. Test with a resumable file. Gaming pauses eligible browser downloads, including new ones. Normal requests resume only for IDs paused by NYOR. The browser API requires downloads permission. No file names or URLs are sent to NYOR. Owned IDs remain in extension storage.
4. Turn protection off and verify downloads resume before disconnecting or removing the extension. If a server refuses resume or the browser is closed, check the download list manually. On app exit or stale heartbeat the companion requests resume. Disconnect removes registration values. Remove the extension separately.

## Updates and tests

NYOR checks the GitHub raw release.txt at startup and every six hours unless disabled. Check now displays release notes. Install and reopen downloads the EXE after your click, checks SHA-256 and assembly version against the same GitHub repository, and replaces NYOR.exe with a backup. The app attempts rollback on immediate exit. Keep the backup until launch is verified. The GitHub repository is the trust source. The checksum is not an independent publisher signature. The updater covers the desktop EXE only. For extension changes use the full ZIP and reload the companion.

Run src/build.cmd on Windows x64 with .NET Framework 4.8 in a clean test account. Run node src/browser-test.js for simulated companion checks. The Windows workflow checks package integrity, launch, second launch, source build, profiles, navigation, transfer behavior and installer handoff.

## Version 1.4.0

- In 1.3.0, switch to Normal and choose Updates → Check now → Install and reopen. Keep your registered 1.3.0 companion. Its message format is unchanged.
- Each card shows a short latency trend. The rolling loss chart waits for ten valid samples while raw missed counts remain available. A spike marks latency at least 25 ms or 50% above the recent median, whichever increase is larger, after ten successful samples. These are probe statistics.
- Overlay opens a draggable, always-on-top status panel for the selected target. Right-click to close it. Use a windowed or borderless game. Exclusive fullscreen may cover it.
- History retains the last 100 completed sessions of at least one second locally. Clear history removes the stored rows. Process matching now scans every two seconds.
- With browser protection enabled, full pause remains the default. Optional Smart pacing uses the current game limit as a combined average target for connected browsers. It alternates pauses and resumes based on observed throughput. Expect bursts, sampling delay and overshoot, especially with short downloads. Only use it with resumable downloads. NYOR direct transfers have their own separate rate limit. Switch to Normal to release controls.
- Future updates check free space, retry locked files, check the new window and restore the previous executable on an early crash. If launch remains unconfirmed, the installer displays the backup location for manual recovery.

## Version 1.5.0

Use Normal → Updates → Check now → Install and reopen from 1.4.0. Your existing companion is compatible.

Bandwidth shows the age of each browser report. Reports four seconds old stop contributing to pacing. A stale connection clears the comparison when no fresh browser remains. The latest 60 successful Cloudflare pings in each group are summarized by their median. Idle means no observed downloads in connected browsers. Other apps, devices and streaming can still affect ping. The comparison shows association, not causality or game-server latency. Use Reset samples after switching connections.

For resumable downloads, enable Protect during Gaming, Smart pacing and optionally Adjust target with ping. Collect 10 idle replies before testing. Three active replies at least 25 ms above the idle median reduce the browser target by 25 percentage points. Eight active replies within 10 ms above baseline or lower restore one step. Paused intervals are skipped. Misses interrupt streaks. The minimum is 25% of the profile rate rounded down, at least 1 Mbps. Normal releases the limit. Managed downloads retain their own profile rate. Short pauses and bursts are expected.
