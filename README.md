# NYOR Network Manager · 1.7.1 security review

**Distribution suspended.** Microsoft Defender reported a severe Trojan detection on a 1.7.0 ZIP. The exact signature, the hash of the quarantined copy and the root cause have not been confirmed. Keep the item quarantined. Do not launch, restore, allowlist or reinstall NYOR from archived copies.

The 1.7.0 ZIP and standalone executable have been withdrawn from the current branch. The update feed is closed. Older clients may report invalid release metadata. Existing installations, cached copies, older archives and Git history are unaffected. No previous version is being recommended as a substitute.

1.7.1 is a source-only investigation. There is no approved executable. Checksums and successful builds do not establish safety.

## Rust migration · 1.8.0-alpha.13

The [Windows Rust preview](rust/) is a separate implementation. It keeps the security hold and leaves the original C# source intact. No EXE or ZIP is published. See [feature coverage and testing](rust/README.md).

![Rust Alpha 13 dashboard with simulated readings](rust/dashboard-iris.png)

[Light theme preview](rust/dashboard-light.png) · Both previews use simulated readings rendered offline.

## Legacy C# network overview

The dashboard combines a collapsible icon sidebar, gateway and session details, three connection scores, latency and traffic charts, and app download rates. Select a panel to inspect the relevant workspace. The Health view retains the detailed target history.

![NYOR dashboard design with sample data](preview.png)

This preview uses the dashboard renderer with simulated measurements and a representative window frame. Browser rates are illustrative. The review source disables the native browser connection, update installation and sign-in registration. See the [audit and release criteria](SECURITY.md).
