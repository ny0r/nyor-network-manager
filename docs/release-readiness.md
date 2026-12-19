# Rust release readiness — security hold

Status: BLOCKED for binary distribution. This checklist is not release approval.

## Development evidence

- Offline signing preparation and public key inspection: automated tests passed.
- Synthetic Ed25519 signature and trust rejection: automated tests passed.
- Updater presentation fails closed without trusted keys.
- Rollback fixtures cover failed settings restoration and Windows locked files.
- Windows CI evidence: https://github.com/ny0r/nyor-network-manager/actions/runs/50469914048

## Mandatory outstanding gates

- [ ] Obtain the original Defender detection details and resolve the incident; retain quarantine.
- [ ] Complete independent source, dependency and build provenance review.
- [ ] Generate publisher key offline and independently verify public key fingerprint.
- [ ] Review secure updater integration and crash recovery before enabling either.
- [ ] Complete interactive Windows 10/11 testing using separately approved builds.
- [ ] Verify final package integrity and scan results; record exact hashes and definitions.
- [ ] Resolve Windows publisher signing requirements; Ed25519 is not Authenticode.
- [ ] Synchronize final version metadata and obtain explicit release approval.

## Hold invariants

Keep TRUSTED_KEYS empty, the updater disconnected, and downloads/release.txt suspended. Do not publish EXE or ZIP artifacts, restore quarantined files, or bypass Defender. Passing CI is evidence of specific tests only, not a declaration that a package is safe.

See [offline release signing](offline-release-signing.md).
