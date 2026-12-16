# NYOR Network Manager 1.7.0

A portable Windows 11 desktop monitor for comparing router and internet latency during a game.

[Download the Windows ZIP](https://github.com/ny0r/nyor-network-manager/raw/main/downloads/NYOR-Network-Manager-v1.7.0.zip) · [SHA-256](downloads/SHA256.txt)

![Network health dashboard with simulated probe data](preview.png)

*Earlier dashboard preview with simulated data. The current sidebar includes additional pages.*

## 1.7.0 — Intelligent Network Optimization Edition

Use Normal → Updates → Check now → Install and reopen from 1.6.0. Keep the existing browser companion. Back up settings in Alerts before changing profiles. Schedules, automatic compact view, hardware sampling and repeated-miss pauses start off.

- **Overview** shows a Cloudflare score ring, a readiness estimate and PC traffic. Use the arrow in the header to collapse navigation. The traffic sparkline appears on wider windows. Appearance includes 32 color swatches. Search Settings for hide, motion or trends to customize the dashboard.
- **Automation** uses 0 for Aggressive, 1 for Balanced and 2 for Relaxed. With Smart pacing and Adjust target with ping enabled, these apply half (minimum 5 ms), the original, or twice the Alerts sensitivity. Repeated misses can request an eight-second browser pause after three consecutive paired misses with router replies, with a 30-second cooldown. Actual timing depends on the companion. Normal releases controls. These are probe signals, not a measurement of a game server.
- **Rules** use saved process profiles. Choose the process, protection level and browser Mbps, then Save rule. A zero target follows the managed limit. Schedule is local time, start inclusive, end exclusive, supports overnight, and uses Auto only. Equal hours disable it. A detected game takes priority. Scheduled time is recorded under Schedule. The scheduled rate is the NYOR cap. Set Browser Mbps to zero in Alerts if the browser should follow that cap. Optional automatic compact view opens when a visible dashboard enters Gaming. Session summaries and background warnings require Tray alerts.
- **Tools** shows recent miss counts and streaks, connection guidance and daily adapter totals while NYOR runs. Totals are saved about once a minute and at clean exit. Multiple adapters can count the same bytes. Gaming shows the last 60 PC speed samples. Diagnostics ranks tracked downloads only. Resource Monitor covers other Windows apps. Background traffic warnings are estimates. Benchmark DNS manually sends three standard UDP queries for example.com to each of 1.1.1.1 and 8.8.8.8. It does not change DNS. Save report exports a local text summary.
- **Overlay** uses 0 Classic, 1 Bar and 2 Full in Settings. Bar and Full graph ping. Full can sample Windows CPU, available RAM and estimated 3D utilization (up to 48 engine counters) every four seconds. Missing counters show a dash. FPS source accepts a live, simple single-game PresentMon CSV with FrameTime or MsBetweenPresents in milliseconds. The estimate uses up to 120 complete recent rows. Select a file again after restart. NYOR does not install a capture driver. Use windowed or borderless games.
- **Settings** lets you search, jump to and reset individual options. Choose Ctrl + Shift + F1 through F12 for the overlay. Import and export cover the listed numeric and toggle preferences. Use Alerts for full local settings backup including profiles. Updates displays the changelog. The updater verifies the copied helper and retries temporary file locks during recovery.
- **Testing** includes schedule boundaries, paired probe failures, automatic recovery, simulated browser controls, synthetic FPS timing, page and overlay cycling, a short memory and handle growth check, and a Windows upgrade from the packaged 1.6.0. Hardware performance and internet quality depend on your PC and network.

## 1.6.0 — Professional Gaming Edition

From 1.5.0, finish transfers, select Normal and open Updates → Check now → Install and reopen. Your current browser companion remains compatible. For manual installation extract the ZIP into a separate writable folder. Keep the old folder while its extension is loaded.

- **Appearance** previews twelve accents and offers a custom color, gradient or flat AMOLED cards, mini trend visibility and reduced motion. The selected chart, target and visible window bounds are saved on exit.
- **Overlay** uses Ctrl + Shift + F9. The sidebar works if another app owns that hotkey. Set width, font size, opacity, lock, click-through and visible metrics. Auto visibility follows gaming mode. A manually opened panel stays open. Use windowed or borderless play.
- **Diagnostics** compares the router with two internet targets. The last 60 rounds show probe status. After ten samples the indicative Cloudflare score subtracts three points per percentage point of missed replies, one per millisecond of jitter and 0.35 per millisecond of mean latency above 30 ms. Three paired internet misses flag possible disconnection. Two replying rounds clear it. A missed probe cannot identify an ISP fault or establish game packet loss.
- **Guided bufferbloat check** takes ten idle Cloudflare replies with PC rates under 1 Mbps. Start a sustained download or upload yourself, ideally saturating the connection. The test compares the next ten successful replies at 5 Mbps or more with the baseline. Repeat separately by direction. The app does not generate test traffic or certify line saturation.
- **Traffic** ranks NYOR managed downloads and Brave and Chrome companion reports. Check Bandwidth for companion availability. Rate measurements are sampled at different times. Additional activity is an estimate. Open Resource Monitor → Network for other processes and per-process send and receive rates. No driver, administrator access or system-wide bandwidth limiter is installed.
- **Gaming** counts LDPlayer frontend and engine processes separately. Several processes can belong to one emulator. Profiles retain individual caps. In Alerts, set Browser Mbps to zero to follow profiles or choose a separate target for Smart pacing. Sensitivity controls the increase above idle for adaptive pacing.
- **Analytics** covers today, seven or thirty local calendar days by session start. The newest 1,000 completed sessions since 1.6 include Cloudflare mean ping, successive-reply jitter, misses and total PC adapter bytes during play. Session start hours are ranked by mean reply latency. Select two rows to compare. CSV exports the selected period. Clear history removes both sets of logs. Older summaries stay in History.
- **Alerts** offers opt-in high ping, suspected congestion, disconnect, reconnect and gaming notices. Enable tray alerts in Overview. Do Not Disturb suppresses notifications. Choose a local WAV below 5 MB for sound. Profile and preference writes retain previous copies. Backup settings takes a local snapshot. Restore requires Normal and restarts NYOR. Update downloads retry a connection failure once. Startup failure after replacement triggers the existing rollback when the new process exits early. A slow or unresponsive process keeps a backup for manual recovery.
- Periodic game scans run off the UI thread. Performance varies with hardware. No CPU or memory reduction is guaranteed.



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
