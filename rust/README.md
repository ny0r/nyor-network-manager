# NYOR for Windows · Rust source preview

![Alpha 13 dashboard with simulated readings](dashboard-iris.png)

The dashboard previews use simulated network and FPS readings rendered offline. [Light theme](dashboard-light.png) · [Dashboard controls and scoring](#alpha-13--dashboard) · [Alpha 4 security panel](security.png)

The distribution hold in [SECURITY.md](../SECURITY.md) remains in effect. The Rust project has no dependency on the old executable or its updater. Changing languages does not resolve the original alert.

| Workspace | Current scope |
| --- | --- |
| Dashboard | Collapsible sidebar, three network scores, customizable charts, daily usage, gaming score and transfer status |
| Network health | Concurrent Windows ICMP probes of the router, Cloudflare and Google, recent 60 samples, five minutes and session counts |
| Gaming & files | LDPlayer defaults, editable process list, Auto, Gaming and Normal, managed HTTPS queue with pause, resume, reorder and cancellation |
| History | Up to 200 recent events in memory and optional local game summaries |
| Security | Release hold, download checks, browser status and local privacy controls |
| Diagnostics | Latest 60 aligned rounds with timeout patterns and suggested checks |
| Settings | Choose a theme and customize the overlay. Save router, timeout, adapter, target, sidebar state, game list, mode, cap and profiles |
| Performance | CPU, RAM, busiest Windows 3D engine and optional frame rate with 60 samples per graph |

The initial router is 192.168.110.1. All interfaces may count VPN traffic twice. Select a specific interface if needed. Probe errors are separate from timeouts. Jitter compares adjacent successful replies. Scores use the previous loss, delay and jitter formula after ten valid probes. They are estimates of ICMP quality.

Game detection checks local process names. The default 20 Mbps cap is a pacing target for a NYOR file only. No router settings, system traffic, other apps or browser transfers are changed. Pauses and cancellation take effect between reads. File extension restrictions do not verify content. Direct links only, HTTPS with platform certificate checks, no redirects or automatic opening. Downloads are capped at 2 GiB. A prefix check inspects up to 512 bytes before saving. The destination requires NTFS streams and hard links. Closing during a transfer can leave a partial file.

No browser host, autorun or self-update in this alpha. Settings carry a format version and migrate forward in memory, and newer files are refused. Prior settings and history remain untouched. The root preview image is the C# design reference.

### Verification

Use a Windows development environment with Rust and MSVC. CI runs cargo fmt --check, cargo test --locked and cargo check --locked --bin nyor. The layout fixture uses synthetic data and no live network workers. Cross-platform logic can also be checked with cargo test --locked --lib. Interactive Windows desktop testing, actual network latency, file transfer throughput and Defender clearance remain separate checks before release.

### Controls

Use **Gaming & files** to add up to 32 process-specific limits. Auto chooses the first matching profile before the general process list. Manual Gaming uses the general limit. Normal removes pacing. Only NYOR transfers can be paced.

Choose **Save settings & profiles** after editing. The local file is `%LOCALAPPDATA%\NYOR-Rust\settings.json`. A replacement keeps the previous version in `settings.previous.json`. URLs, CSV paths and performance history stay out of saved preferences. A corrupt configuration falls back to the previous file when available.

**Hide to tray** is available when Windows creates the icon. The tray menu opens the main window, switches modes, toggles the overlay or exits. Closing the main window exits. The overlay is a separate click-through window for windowed or borderless games. Exclusive full-screen apps may cover it.

Drop a local, single-game PresentMon CSV onto **Performance** for FPS. The parser expects simple comma-separated fields and a numeric FrameTime or MsBetweenPresents column in milliseconds. It reads up to 120 completed rows from the last 64 KiB and stops displaying the value after five seconds without file writes. It does not start a capture. Missing counters show a dash.

The [synthetic benchmark](examples/sample_bench.rs) times the three-target statistics calculations only. It excludes ICMP, Windows counters, graphics and process enumeration. The Windows CI tests use simulated data and do not establish runtime performance or security clearance.

### Alpha 3 · Diagnostics and gaming history

![Diagnostics view with simulated probes](diagnostics.png)

**Diagnostics** compares the three probes from each monitoring round. The page highlights the most recent exception in the last 60 rounds, even if the latest sample is clear. The timeline starts fresh after applying a gateway change or adjusting the timeout. Each round has one category, in order of precedence.

1. A probe error occurred.
2. The router timed out.
3. Both public destinations timed out while the router replied.
4. One public destination timed out while the router replied.
5. All destinations replied.

These checks share the existing monitoring traffic. Three long-lived workers replace per-round thread creation. A missed ICMP reply cannot establish in-game packet loss.

**Settings** offers four overlay positions, three sizes, three accent colors, optional jitter and hardware lines, and automatic visibility when a matching game starts or stops. Use Save settings & profiles for the next launch. Alpha 2 preferences load with defaults for the new fields.

**History → Game sessions** is opt-in. Enabling recording starts with the next detected game sample. Save the choice to persist it. The newest 100 summaries are stored in `%LOCALAPPDATA%\NYOR-Rust\sessions.json`. They include process name, time, duration, Cloudflare counts and latency, and simultaneous public timeouts while the router replied. The selected HUD target does not change this baseline. Summaries are written on transitions, about once a minute during play and on normal exit. Clearing history deletes these summaries. Disable recording first to prevent a running game from starting a new entry. Network events remain in memory.

### Browser integration review

The legacy companion requests downloads, native messaging, local storage and alarms. It reports a browser label and counters. The Rust app registers no messaging host and exposes no browser command channel. The companion now reconciles download ownership after disconnection during an in-flight pause and ignores stale replies. The mock test covers this race and preserves a download already paused by the user. A browser crash between pause and ownership storage could still leave a download paused. Native host authentication, crash recovery and real Brave and Chrome tests remain open. Keep integration disabled.

### Alpha 4 · Security and release checks

Rust 1.95 or newer is required. The Windows font stack now uses skrifa through eframe 0.34.3. CI checks the target dependency graph for the retired ttf-parser package. Existing profile and history formats are unchanged.

The download field masks links by default. Review the destination hostname before starting a transfer. Downloads use a per-file limit of 2 GiB even without a Content-Length header. The prefix check recognizes common format signatures and checks text samples for UTF-8. It can reject legitimate nonstandard formats and cannot detect every unsafe file. No download is opened automatically.

CI builds a temporary Rust EXE and single-file inspection ZIP, verifies their content and scans both. The Windows runner verifies the EXE digest again before invoking its offline check. This mode uses 1,200 synthetic updates, eight headless pages, sidebar and size changes, game detection transitions, bounded histories and UI tessellation. It skips real network requests, user settings, tray registration and GPU display. The original quarantined version is never launched. No artifact is uploaded.

Passing these checks does not lift the release hold. Authenticode signing, resolution of the original detection, interactive Windows testing and review of the final distribution package remain open.

### Alpha 5 · Queue and appearance

**Gaming & files** accepts up to 20 waiting direct links and runs one transfer at a time. Use Up, Down or Remove to edit the order. Hold next file stops the queue after the current file. Pause and Cancel apply to the current file only. A completed, cancelled or failed transfer advances to the next file unless the queue is held. Waiting links are discarded on exit. The display shows the source host and file type, without query strings. Transfers retain Alpha 4's HTTPS, file type, size and zone checks.

**Settings → Appearance** provides Iris, AMOLED, Ocean and Rose with an optional custom accent. Dark custom colors are lightened for readability. Save settings & profiles to retain your choice. Earlier preferences default to Iris.

Idle UI wakeups are scheduled once per second. Process enumeration runs about every two seconds and refreshes immediately on process-list changes in settings. The monitor retains matching process names only. Game activation and restoration can lag by about two seconds or longer during slow probe rounds.

### Alpha 5 release checks

The scanned Rust executable supports three separate CI checks. The offline check drives navigation using synthetic pointer events before the 1,200-round simulation. The network check samples CPU and peak working set during 20 live rounds against loopback, Cloudflare and Google from the Windows runner. ICMP filtering on the runner may prevent public replies. These measurements describe the runner only. The window check requests an actual desktop window and exercises all eight navigation targets with programmatic clicks. Alpha 6 requires a successful native window check.

The distribution hold remains in force. No signing, release upload, native browser integration or automatic installer is enabled. Real-device gaming, actual transfers, tray recovery, hardware rendering, the original Defender investigation and final package approval remain separate release checks.

### Alpha 6 · Windows startup and interrupted downloads

The Windows renderer uses wgpu with DirectX 12. A normal initialization failure shows a Windows dialog. CI checks the adapter backend and all eight navigation targets. A failed window check now fails the job. Keep Cargo.lock under review when updating dependencies. The GPU allocator and wgpu-hal need compatible Windows bindings.

During an active download NYOR can reconnect twice after a body read failure, after the header has been validated and written. The original must have a known length and strong ETag. The response must match the requested byte range, ETag and remaining length exactly. An unverifiable response stops the job. Restart that file by adding its link again. No URL or resume data is saved across restarts.

The network check uses the running NYOR process as a controlled game profile. It verifies Auto detection and removal of the cap when the profile is cleared. A real game session, throughput and frame timing require a separate Windows gaming machine. On that machine compare the same scene with monitoring off and on, confirm the detected process, compare frame times and latency while downloading an approved test file, and verify recovery to Normal after exit.

Publisher verification is read-only. Run Verify-Signer.ps1 with -Path and -ExpectedThumbprint from a trusted out-of-band source on a future signed candidate. CI tests rejection of an unsigned build. No certificate, private key, signing service or publication permission is included. The unresolved incident and distribution hold still apply.

### Alpha 7 · App icon and transfer pacing

![NYOR violet and mint icon](assets/nyor.png)

The Windows x64 MSVC build uses the Windows SDK resource compiler to embed the ten-size ICO. The sidebar, window and tray use PNG renders of the same vector mark. Select the mark when the navigation is collapsed to expand it. Windows CI extracts the executable icon after the Defender scan and checks the two brand colors.

Transfer pacing now accounts for short timer overruns between writes. A Windows loopback test interrupts a text file halfway through, removes the simulated gaming cap and checks the resumed contents, Internet zone tag and temporary file cleanup. A second test changes the validator and expects recovery to refuse the file. These tests exercise local writes using a test-only HTTP server. App links still require HTTPS. Local throughput is independent of ISP speeds or game performance.

### Alpha 8 · Ping and download activity

In Settings, enable **Traffic & NYOR cap** and save to add the selected adapter's download and upload rates and the current managed transfer limit to the overlay. The cap only applies to NYOR downloads. Earlier settings leave this optional line off.

Diagnostics compares Cloudflare replies when download traffic is at most 1 Mbps with replies at 5 Mbps or more. Both groups exclude uploads above 1 Mbps, missing rates and local errors. Timeouts are counted separately. The difference appears after ten successful replies in each group. Restart the comparison to measure a fresh interval. Changing the adapter, router or timeout also resets the live comparison.

History keeps independent totals for each detected game if recording is enabled. Old summaries have no traffic breakdown. A game summary covers the whole session even if the live comparison is reset. The rates cover all apps on the selected interfaces. Cloudflare ping cannot establish the game's latency or the cause of a slowdown.

### Alpha 9 · Ping alerts and game reports

- The app compares each Cloudflare reply with the upper median of the previous 30 replies after at least 10 replies. Two consecutive replies at least 40 ms above that baseline or three consecutive timeouts trigger an alert. Probe errors interrupt both streaks. After a gap longer than 10 seconds the detector starts fresh.
- Alerts appear in the app and any visible overlay for eight seconds, with a 30-second cooldown during continuous monitoring. Dismiss an alert in the app. Settings lets you mute banners, adjust the threshold from 10 to 250 ms and move the overlay inward from the chosen corner. Events remain in memory even when muted. These probes do not establish game packet loss.
- Enable recording in History to use **Copy report**. It writes a plain-text session summary including the process name to the clipboard on request. The app does not upload reports.
- Gaming & files offers 5, 10, 20, 30, 50, 75 and 100 Mbps presets plus the custom slider. Auto still prefers a matching profile. Only NYOR transfers are paced. Save settings & profiles to retain changes.

### Alpha 10 · Adaptive pacing and gaming performance (updated for Alpha 11)

In **Gaming & files**, enable **Adjust NYOR downloads when ping rises** and save your settings. The default is off, including on upgrades. Only the NYOR transfer and its waiting queue are affected while a gaming cap is active. The controller uses existing probes without extra network requests.

- After ten replies, the reference is the upper median of up to 30 previous replies from the active reference. Two consecutive replies above the reference by at least the configured spike threshold halve the cap, rounded up. Three consecutive replies at twice that threshold pause transfers. Three consecutive simultaneous public timeouts with a router reply also pause them. Filtered ICMP can trigger this even if web traffic works.
- Five consecutive Cloudflare replies less than half the threshold above baseline resume at the reduced rate. Five more restore the configured cap. Alpha 11 requires a valid baseline before reacting to timeouts. A pause takes effect between blocking reads. Manual pause and Hold next file are independent.
- Normal mode, disabling adaptive pacing, ending a detected game or losing the monitor clears automatic holds. Changes to monitoring settings can also reset the controller. If probes remain unavailable, turn off adaptive pacing to release its hold.
- **Performance** shows the current pacing state, recovery progress and up to 60 rounds of local PresentMon FPS paired with Cloudflare ping. Pearson correlation needs ten valid pairs with variation in both. The comparison resets on game, adapter and capture changes. CSV readings may cover overlapping frames. The display measures association with public ICMP latency, not game-server delay or causation.

The release hold continues. Automated tests simulate process changes and network conditions. Physical gaming hardware and signed release validation are still pending.

### Alpha 11 · Missing ping data

Gaming & files and Performance show which public ping target controls pacing. Cloudflare and Google each need ten replies for their own baseline. If the active target misses three readings, an available backup with an established baseline takes over. The app keeps the new target until it too becomes unavailable. Switching resets consecutive counters and preserves an existing hold until recovery.

If no baseline exists, NYOR keeps the configured gaming cap even with repeated dual timeouts. After 15 consecutive missing readings a target loses its baseline. Without a usable backup, the automatic hold clears and learning starts again. A monitoring gap over ten seconds also restarts learning. This never clears manual Pause or Hold next file. Resetting the Diagnostics timeline or comparison no longer changes pacing.

Only adaptive control switches targets. Cloudflare alerts, session summaries and FPS comparisons retain their previous reference. The existing Windows network check now feeds the same live probe results into the controller and checks that fully filtered public probes cannot suspend the queue.

### Alpha 12 · Monitor recovery

If readings stop for more than 12 seconds, NYOR clears stale live graphs and ends any recorded session at its last valid round. Lifetime probe counts for the current app run remain intact. Old buffered readings are skipped. An overlay following game detection hides until a fresh game sample arrives. A manually enabled overlay shows a waiting message. Auto keeps the last detected game's configured cap until monitoring returns. Normal removes that cap. Neither manual pause nor Hold next file is cleared.

When the monitor channel disconnects, the live app retries after 2, 5 and 15 seconds, then offers **Restart monitor**. Thirty accepted rounds restore the automatic retry budget. A slow but connected worker is never duplicated. If it remains stuck, exit and reopen after any transfers finish.

If a selected network adapter disappears from the system list, NYOR suspends adaptive pacing and leaves the adapter selection unchanged. The **Choose adapter** shortcut opens Settings. After the adapter returns, the first transfer rate is discarded to avoid a misleading spike. Ping probes use the Windows route independently of the traffic adapter. The Windows test suite simulates channel loss, delayed readings and adapter changes.

### Alpha 13 · Dashboard

Choose a target to see its ping history, jitter and recent loss. The three rings use the existing ICMP quality estimates. Hover over a graph for each measured value. Compact shortens the graphs and hides secondary explanations. Customize opens Settings, where you can show or hide six widgets, turn off chart animation and select Light, Iris dark, AMOLED, Ocean or Rose. Save settings & profiles retains your choices.

**Today** counts received and sent bytes on the monitored adapter from valid readings while NYOR runs. The day rolls over at midnight in the Philippines (UTC+8). Usage combines the selected interfaces over time. Virtual adapters can double-count traffic. Idle app time, missing readings and sleep gaps may make totals differ from provider billing. Totals are in memory by default. Optional local storage in usage.json keeps just the day and two byte totals, updated about once a minute and on normal exit. Clear daily totals removes the saved file and resets the current counters.

**Gaming score** is an estimate out of 100. It combines 70% Cloudflare quality over the last 60 rounds with 30% average paired FPS relative to a 60 FPS target. FPS above 60 earns the same credit. Load a live single-game PresentMon CSV on Performance. At least ten paired samples and a valid network score are required. This estimate cannot measure the game server directly.

### Update engine core (not active)

`update`, `rollback` and the settings `schema` field are library code only. Nothing calls the engine, no network or launch code exists in it, and CI enforces both. Release metadata must carry a detached Ed25519 signature that verifies against `update::TRUSTED_KEYS`, which is empty until the publisher commits a public key. Downloads are checked for size and SHA-256, installs keep the previous file and a settings snapshot, and an unconfirmed update is undone at the next start. A Windows install path remains before any release. Authenticode publisher signing is deferred, so `Verify-Signer.ps1` is optional for now, and the hold in SECURITY.md is unchanged.

#### Release signing procedure

1. On an offline machine run `openssl rand -hex 32 > nyor-release.seed`. Keep the seed offline and backed up. It is ignored by Git and must never be committed.
2. Run `cargo run --example release_tool -- pubkey nyor-release.seed` and commit the printed 32 bytes to `update::TRUSTED_KEYS`. Remove the test that requires the list to be empty in the same change.
3. For each release, publish `release.json` (schema 1) and sign it with `release_tool sign`. Publish the hex output as `release.json.sig`. Always run `release_tool check` against the published bytes before announcing.
4. To rotate, add the new public key beside the old one, ship that build, then remove the old key in a later release.

The signature covers the exact manifest bytes, so any later edit invalidates it. A signed manifest still requires the SHA-256 match before installation. None of this lifts the hold in SECURITY.md.

#### Release checklist while Authenticode is deferred

1. Build in CI and note the run, which scans the exe and ZIP with Microsoft Defender.
2. Publish the SHA-256 of every file beside the download.
3. Sign `release.json` offline and run `release_tool check` on the published bytes.
4. State in the release notes that the build is unsigned, so Windows shows an unknown publisher and SmartScreen may warn. Link the scan run.
5. When a certificate is obtained (an OV certificate or SignPath Foundation for open source), sign `nyor.exe` with a timestamp and verify it with `Verify-Signer.ps1 -ExpectedThumbprint <thumbprint>` before the manifest is signed.
