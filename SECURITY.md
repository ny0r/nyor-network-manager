# NYOR 1.7.1 security and reliability review

17 December 2026 · Distribution suspended · No executable approved

Microsoft Defender quarantined a downloaded 1.7.0 ZIP as a severe Trojan. The reporter did not run it. The alert does not establish execution or identify which archive member triggered detection. The exact threat name, client definitions and SHA-256 of that copy are unknown. Keep it quarantined. Do not add exclusions or use a cached build.

## Evidence

Original repository revision `babbba6c7b6f4be584ebbde774034580f4c4bb2f`. SHA-256 of the published samples

| File | SHA-256 |
| --- | --- |
| NYOR-Network-Manager-v1.7.0.zip | `a70ebd9cdaf5fa8e2ce8c0eaa7ae1f801fc33187ca9f182ed4265b7f11655975` |
| NYOR.exe | `985af9c0c6eb489ab65c08349ff12535ee43229de1971b4822dd6b3862a5c86d` |

The repository archive contents were compared with the published sources and executable. A local reconstruction using Mono C# 6.12 and .NET Framework 4.8 reference assemblies matched the executable byte for byte. The PE had no Authenticode signature. A match links the sample to those inputs and does not establish that either is trustworthy. The original executable was never launched in this review.

[Windows Defender scan](https://github.com/ny0r/nyor-network-manager/actions/runs/49927362428) checked both pinned files after verifying their hashes. Engine 1.1.26110.10 and definitions 1.467.31.0 did not reproduce the report. The client may have different definitions, settings or file bytes. Classification remains unresolved.

## Source review and response

- **Update trust.** The previous user-confirmed installer downloaded an executable and checksum from the same mutable branch, then replaced and reopened the application. A compromised publisher account could change both. The feed is suspended. The review source removes remote update, replacement and relaunch code.
- **Browser and startup.** The previous extension used native messaging with a specific extension ID, browser name, numeric counters and a pause decision. Reusing a local host without revalidating its identity was a trust gap. Native registration, host entry and sign-in registration are disabled in the review source. Existing registry entries and installed copies are unchanged. If a browser download remains paused, check it in the browser before resuming any trusted file.
- **Other activity.** Reviewed game process matching, ICMP checks, optional DNS tests, user-selected HTTPS file saving, local session data and launching Windows Resource Monitor by system path. No clear arbitrary remote command handler was found in the reviewed paths. Static analysis cannot exclude malicious behavior. No third-party runtime package manager dependencies were identified in the desktop build.
- **Containment.** The current branch excludes the 1.7.0 archive and standalone executable. Older archives, Git history and caches remain. The build script only compiles a temporary library and deletes it. CI checks the hold, compiles fixtures and exercises the extension with a mock. No Windows UI execution or live companion integration test has been performed on this revision.

## Before any release

1. Collect the exact Defender threat name and definition version from Protection History without restoring the file. Compare any already recorded download hash with the published sample.
2. Obtain an independent determination through [Microsoft Security Intelligence](https://www.microsoft.com/en-us/wdsi/filesubmission). No submission or verdict is recorded. Suggested case description follows.

   > Please classify the NYOR Network Manager 1.7.0 ZIP and embedded unsigned Windows executable. A download was quarantined as a severe Trojan before execution. A separate Defender scan of the published samples did not reproduce the alert. Please identify the affected member and detection. Distribution is suspended.

3. Review the determination and resolve any findings. Require authenticated release metadata before restoring automated installation: an Ed25519 signature that verifies against a public key committed in the application, plus a published SHA-256 for every file. Authenticode publisher signing is deferred until a certificate is available. Until then releases are unsigned, Windows shows an unknown publisher and SmartScreen may warn, and each release note must say so and link the matching Defender scan. Do not restore automated installation without the manifest signature. Review the native host location and identity independently.
4. Test startup, resizing, DPI, browser recovery and settings migration in an isolated Windows environment after clearance. Verify hashes and scan the final archive and all packaged executables before approving distribution. A passing CI job alone cannot release the app.
