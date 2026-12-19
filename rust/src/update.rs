//! Update engine core: typed errors, release metadata and download verification.
//!
//! This module performs no network access and never launches or replaces anything.
//! It is inert until a caller supplies a host allowlist. The default is empty, so
//! every manifest is rejected. Signature verification is implemented, but no
//! publisher key is configured and installation remains disabled.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    cmp::Ordering,
    fmt, fs,
    io::{self, Read},
    path::Path,
};

pub const MANIFEST_MAX_BYTES: usize = 64 * 1024;
pub const SUPPORTED_SCHEMA: u32 = 1;

/// Every failure leaves the installed application untouched.
#[derive(Debug, PartialEq)]
pub enum UpdateError {
    /// The publisher has paused distribution. Not a failure of the client.
    Suspended,
    ManifestTooLarge,
    ManifestInvalid(String),
    UnsupportedSchema(u32),
    BadUrl(&'static str),
    HostNotAllowed(String),
    BadDigest,
    BadVersion(String),
    Downgrade,
    TooOld {
        required: String,
    },
    TooLarge,
    SizeMismatch {
        expected: u64,
        actual: u64,
    },
    HashMismatch,
    NoTrustedKeys,
    BadSignature,
    Io(String),
}
impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use UpdateError::*;
        match self {
            Suspended => write!(f, "Updates are paused by the publisher"),
            ManifestTooLarge => write!(f, "Release information is too large"),
            ManifestInvalid(e) => write!(f, "Release information is invalid · {e}"),
            UnsupportedSchema(n) => write!(f, "Release format {n} is not supported"),
            BadUrl(why) => write!(f, "Download link rejected · {why}"),
            HostNotAllowed(h) => write!(f, "Download host {h} is not trusted"),
            BadDigest => write!(f, "Release checksum is malformed"),
            BadVersion(v) => write!(f, "Version {v:?} is malformed"),
            Downgrade => write!(f, "Release is not newer than this version"),
            TooOld { required } => write!(f, "Install version {required} first"),
            TooLarge => write!(f, "Release exceeds the size limit"),
            SizeMismatch { expected, actual } => {
                write!(f, "Downloaded {actual} bytes, expected {expected}")
            }
            HashMismatch => write!(f, "Downloaded file does not match its checksum"),
            NoTrustedKeys => write!(f, "No release signing key is configured"),
            BadSignature => write!(f, "Release signature is not valid"),
            Io(e) => write!(f, "File error · {e}"),
        }
    }
}
impl std::error::Error for UpdateError {}
impl From<io::Error> for UpdateError {
    fn from(e: io::Error) -> Self {
        Self::Io(e.kind().to_string())
    }
}

/// `major.minor.patch` with an optional `-alpha.N` style pre-release.
/// A pre-release sorts before its release. Build metadata is not accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: [u32; 3],
    pre: Option<(String, u32)>,
}
impl Version {
    pub fn parse(s: &str) -> Result<Self, UpdateError> {
        let bad = || UpdateError::BadVersion(s.chars().take(32).collect());
        if s.len() > 32 {
            return Err(bad());
        }
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (s, None),
        };
        let mut nums = core.split('.');
        let mut core = [0u32; 3];
        for slot in &mut core {
            let n = nums.next().ok_or_else(bad)?;
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad());
            }
            *slot = n.parse().map_err(|_| bad())?;
        }
        if nums.next().is_some() {
            return Err(bad());
        }
        let pre = match pre {
            None => None,
            Some(p) => {
                let (tag, n) = p.split_once('.').ok_or_else(bad)?;
                if tag.is_empty() || !tag.bytes().all(|b| b.is_ascii_lowercase()) {
                    return Err(bad());
                }
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(bad());
                }
                Some((tag.to_owned(), n.parse().map_err(|_| bad())?))
            }
        };
        Ok(Self { core, pre })
    }
}
impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.core
            .cmp(&other.core)
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}
impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Unknown fields are ignored so newer publishers can add data without breaking
/// older clients. Unknown major schemas are rejected.
#[derive(Deserialize)]
struct Raw {
    schema: u32,
    version: String,
    url: String,
    size: u64,
    sha256: String,
    #[serde(default)]
    min_version: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: [u8; 32],
}

#[derive(Debug, PartialEq)]
pub enum Check {
    /// The feed validated and offers nothing newer.
    UpToDate,
    Available(Release),
}

fn hex_array<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        let pair = s.get(i * 2..i * 2 + 2)?;
        if !pair
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return None;
        }
        *b = u8::from_str_radix(pair, 16).ok()?;
    }
    Some(out)
}
fn hex32(s: &str) -> Option<[u8; 32]> {
    hex_array(s)
}

/// Validate a download link. Direct HTTPS, no credentials, no query or fragment,
/// default port, and a host exactly equal to one allowlist entry.
pub fn check_url(url: &str, allowed_hosts: &[&str]) -> Result<(), UpdateError> {
    let rest = url
        .strip_prefix("https://")
        .ok_or(UpdateError::BadUrl("HTTPS required"))?;
    if url.len() > 2048 || url.bytes().any(|b| b <= 32 || b >= 127) {
        return Err(UpdateError::BadUrl("unexpected characters"));
    }
    if url.contains(['?', '#', '\\']) {
        return Err(UpdateError::BadUrl("no query or fragment"));
    }
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if path.is_empty() || path.contains('%') || path.split('/').any(|p| p == ".." || p == ".") {
        return Err(UpdateError::BadUrl("direct file path required"));
    }
    if authority.contains(['@', ':']) {
        return Err(UpdateError::BadUrl("no credentials or ports"));
    }
    let host = authority.to_ascii_lowercase();
    if allowed_hosts.iter().any(|h| h.eq_ignore_ascii_case(&host)) {
        Ok(())
    } else {
        Err(UpdateError::HostNotAllowed(host))
    }
}

/// Parse and validate release metadata. `current` is this build's version.
fn parse_manifest(
    bytes: &[u8],
    current: &str,
    allowed_hosts: &[&str],
) -> Result<Check, UpdateError> {
    if bytes.len() > MANIFEST_MAX_BYTES {
        return Err(UpdateError::ManifestTooLarge);
    }
    // The publisher's hold marker is a valid answer, not a parse failure.
    if bytes.starts_with(b"SUSPENDED") {
        return Err(UpdateError::Suspended);
    }
    let raw: Raw = serde_json::from_slice(bytes)
        .map_err(|e| UpdateError::ManifestInvalid(e.classify_label()))?;
    if raw.schema != SUPPORTED_SCHEMA {
        return Err(UpdateError::UnsupportedSchema(raw.schema));
    }
    let current = Version::parse(current)?;
    let offered = Version::parse(&raw.version)?;
    if let Some(min) = &raw.min_version {
        if current < Version::parse(min)? {
            return Err(UpdateError::TooOld {
                required: min.clone(),
            });
        }
    }
    check_url(&raw.url, allowed_hosts)?;
    if raw.size == 0 || raw.size > crate::policy::MAX_BYTES {
        return Err(UpdateError::TooLarge);
    }
    let sha256 = hex32(&raw.sha256).ok_or(UpdateError::BadDigest)?;
    if offered <= current {
        return Ok(Check::UpToDate);
    }
    Ok(Check::Available(Release {
        version: raw.version,
        url: raw.url,
        size: raw.size,
        sha256,
    }))
}

/// Ed25519 release keys trusted by this build. Empty until the publisher
/// generates an offline key and commits only its public half here. While empty,
/// every release is rejected, so the engine cannot be used by accident.
pub const TRUSTED_KEYS: &[[u8; 32]] = &[];
const SIGNING_CONTEXT: &[u8] = b"NYOR-release-v1\n";

/// Check a detached lowercase-hex Ed25519 signature over the exact manifest
/// bytes. Any one trusted key may match, which allows key rotation.
pub fn verify_signature(
    manifest: &[u8],
    signature_hex: &str,
    keys: &[[u8; 32]],
) -> Result<(), UpdateError> {
    use ed25519_dalek::{Signature, VerifyingKey};
    if keys.is_empty() {
        return Err(UpdateError::NoTrustedKeys);
    }
    if manifest.len() > MANIFEST_MAX_BYTES {
        return Err(UpdateError::ManifestTooLarge);
    }
    let sig: [u8; 64] = hex_array(signature_hex.trim()).ok_or(UpdateError::BadSignature)?;
    let sig = Signature::from_bytes(&sig);
    let mut message = Vec::with_capacity(SIGNING_CONTEXT.len() + manifest.len());
    message.extend_from_slice(SIGNING_CONTEXT);
    message.extend_from_slice(manifest);
    let ok = keys.iter().any(|k| {
        VerifyingKey::from_bytes(k).is_ok_and(|key| key.verify_strict(&message, &sig).is_ok())
    });
    if ok {
        Ok(())
    } else {
        Err(UpdateError::BadSignature)
    }
}

/// The only public way to read release metadata. The signature is checked
/// before the manifest is parsed, so unsigned or altered metadata is never used.
/// The publisher's unsigned `SUSPENDED` hold marker is the one exception, and it
/// can only stop an update.
pub fn check_signed(
    manifest: &[u8],
    signature_hex: &str,
    current: &str,
    allowed_hosts: &[&str],
    keys: &[[u8; 32]],
) -> Result<Check, UpdateError> {
    if manifest.starts_with(b"SUSPENDED") {
        return Err(UpdateError::Suspended);
    }
    if manifest.len() > MANIFEST_MAX_BYTES {
        return Err(UpdateError::ManifestTooLarge);
    }
    verify_signature(manifest, signature_hex, keys)?;
    parse_manifest(manifest, current, allowed_hosts)
}

trait Label {
    fn classify_label(&self) -> String;
}
impl Label for serde_json::Error {
    fn classify_label(&self) -> String {
        use serde_json::error::Category::*;
        match self.classify() {
            Io => "read error",
            Syntax => "not valid JSON",
            Data => "missing or wrong field",
            Eof => "truncated",
        }
        .to_owned()
    }
}

/// Stream a finished download through SHA-256 and compare size and digest.
/// Reads at most `size + 1` bytes so an oversized file cannot exhaust time or memory.
pub fn verify_file(path: &Path, release: &Release) -> Result<(), UpdateError> {
    if release.size == 0 || release.size > crate::policy::MAX_BYTES {
        return Err(UpdateError::TooLarge);
    }
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(UpdateError::Io("update must be a regular file".into()));
    }
    let file = fs::File::open(path)?;
    let actual_len = file.metadata()?.len();
    if actual_len != release.size {
        return Err(UpdateError::SizeMismatch {
            expected: release.size,
            actual: actual_len,
        });
    }
    let mut hasher = Sha256::new();
    let mut reader = file.take(release.size + 1);
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
    }
    if total != release.size {
        return Err(UpdateError::SizeMismatch {
            expected: release.size,
            actual: total,
        });
    }
    let digest: [u8; 32] = hasher.finalize().into();
    // Constant-time comparison is not needed for a public digest, but fold the
    // bytes anyway so there is one comparison path.
    let diff = digest
        .iter()
        .zip(release.sha256.iter())
        .fold(0u8, |a, (x, y)| a | (x ^ y));
    if diff == 0 {
        Ok(())
    } else {
        Err(UpdateError::HashMismatch)
    }
}

/// What the user interface may show. Transitions only move forward, and any
/// failure lands in `Failed` with nothing changed on disk.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    Available(Release),
    Downloading,
    Verifying,
    /// Digest verified. Not installable until signature verification exists.
    Staged,
    Failed(String),
}
impl State {
    pub fn next(self, event: Event) -> State {
        use {Event::*, State::*};
        match (self, event) {
            (Idle | Failed(_), Begin) => Checking,
            (Checking, Found(r)) => Available(r),
            (Checking, NoneFound) => Idle,
            (Available(_), Start) => Downloading,
            (Downloading, Received) => Verifying,
            (Verifying, Verified) => Staged,
            (Checking | Downloading | Verifying, Error(e)) => Failed(e.to_string()),
            (Staged | Available(_), Dismiss) | (Failed(_), Dismiss) => Idle,
            (s, _) => s,
        }
    }
}
#[derive(Debug)]
pub enum Event {
    Begin,
    Found(Release),
    NoneFound,
    Start,
    Received,
    Verified,
    Error(UpdateError),
    Dismiss,
}

/// Text and button states for the Updates panel. Kept out of the window code so
/// the rules can be tested without a display.
#[derive(Debug, PartialEq)]
pub struct View {
    pub headline: String,
    pub detail: String,
    pub can_check: bool,
    pub can_download: bool,
    pub can_install: bool,
}
pub fn view(state: &State, keys_configured: bool) -> View {
    let (headline, detail, check, download, install) = match state {
        _ if !keys_configured => (
            "Updates paused".to_owned(),
            "Distribution is suspended pending security review. No release signing key is configured.".to_owned(),
            false,
            false,
            false,
        ),
        State::Idle => (
            "Ready to check".into(),
            "No update check in progress.".into(),
            true,
            false,
            false,
        ),
        State::Checking => (
            "Checking".into(),
            "Reading signed release information.".into(),
            false,
            false,
            false,
        ),
        State::Available(r) => (
            format!("Version {} available", r.version),
            "Signature verified. Download when ready.".into(),
            false,
            true,
            false,
        ),
        State::Downloading => (
            "Downloading".into(),
            "Nothing is installed yet.".into(),
            false,
            false,
            false,
        ),
        State::Verifying => (
            "Verifying".into(),
            "Checking size and checksum.".into(),
            false,
            false,
            false,
        ),
        State::Staged => (
            "Ready to install".into(),
            "Verified. Your current version is kept for rollback.".into(),
            false,
            false,
            keys_configured,
        ),
        State::Failed(why) => (
            "Update stopped".into(),
            format!("{why}. Nothing was changed."),
            keys_configured,
            false,
            false,
        ),
    };
    View {
        headline,
        detail,
        can_check: check,
        can_download: download && keys_configured,
        can_install: install && keys_configured,
    }
}
/// One-line status for the Security panel.
pub fn engine_status() -> &'static str {
    if TRUSTED_KEYS.is_empty() {
        "Disabled · no signing key"
    } else {
        "Signed releases only"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const HOSTS: &[&str] = &["updates.example.org"];
    const GOOD: &str = "https://updates.example.org/nyor/nyor.zip";
    fn digest(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    fn manifest(version: &str, url: &str, size: u64, sha: &str) -> String {
        format!(
            r#"{{"schema":1,"version":"{version}","url":"{url}","size":{size},"sha256":"{sha}","channel":"stable","future":{{"x":1}}}}"#
        )
    }
    fn parse(m: &str) -> Result<Check, UpdateError> {
        parse_manifest(m.as_bytes(), "1.8.0-alpha.13", HOSTS)
    }

    #[test]
    fn signature_rejects_tampering_and_untrusted_keys() {
        use ed25519_dalek::{Signer, SigningKey};
        let key = SigningKey::from_bytes(&[42; 32]);
        let other = SigningKey::from_bytes(&[43; 32]);
        let manifest = b"synthetic manifest";
        let mut message = SIGNING_CONTEXT.to_vec();
        message.extend_from_slice(manifest);
        let signature: String = key
            .sign(&message)
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let trusted = [key.verifying_key().to_bytes()];
        assert_eq!(verify_signature(manifest, &signature, &trusted), Ok(()));
        assert_eq!(
            verify_signature(b"altered manifest", &signature, &trusted),
            Err(UpdateError::BadSignature)
        );
        assert_eq!(
            verify_signature(manifest, &signature, &[other.verifying_key().to_bytes()]),
            Err(UpdateError::BadSignature)
        );
        assert_eq!(
            verify_signature(manifest, &signature, &[]),
            Err(UpdateError::NoTrustedKeys)
        );
    }
    #[test]
    fn signature_verification_rejects_oversized_input() {
        assert_eq!(
            verify_signature(&vec![0; MANIFEST_MAX_BYTES + 1], "", &[[0; 32]]),
            Err(UpdateError::ManifestTooLarge)
        );
    }
    #[test]
    fn versions_order() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("1.8.0-alpha.2") < v("1.8.0-alpha.13"));
        assert!(v("1.8.0-alpha.13") < v("1.8.0"));
        assert!(v("1.8.0") < v("1.10.0"));
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.2.3-",
            "1.2.3-a",
            "1.2.3+b",
            "-1.2.3",
            "1.2.3-A.1",
            "99999999999.0.0",
        ] {
            assert!(Version::parse(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn accepts_newer_and_ignores_unknown_fields() {
        let sha = digest(b"x");
        let c = parse(&manifest("1.8.0", GOOD, 10, &sha)).unwrap();
        let Check::Available(r) = c else { panic!() };
        assert_eq!((r.version.as_str(), r.size), ("1.8.0", 10));
    }
    #[test]
    fn same_or_older_is_not_an_update() {
        let sha = digest(b"x");
        for v in ["1.8.0-alpha.13", "1.8.0-alpha.1", "1.7.1"] {
            assert_eq!(parse(&manifest(v, GOOD, 10, &sha)), Ok(Check::UpToDate));
        }
    }
    #[test]
    fn hold_marker_is_reported_not_parsed() {
        let hold = b"SUSPENDED\nNYOR downloads are paused";
        assert_eq!(
            parse_manifest(hold, "1.8.0-alpha.13", HOSTS),
            Err(UpdateError::Suspended)
        );
    }
    #[test]
    fn empty_allowlist_rejects_everything() {
        let m = manifest("1.9.0", GOOD, 10, &digest(b"x"));
        assert!(matches!(
            parse_manifest(m.as_bytes(), "1.8.0", &[]),
            Err(UpdateError::HostNotAllowed(_))
        ));
    }
    #[test]
    fn rejects_unsafe_links() {
        for url in [
            "http://updates.example.org/a.zip",
            "https://user:pw@updates.example.org/a.zip",
            "https://updates.example.org:8443/a.zip",
            "https://updates.example.org/a.zip?token=1",
            "https://updates.example.org/a.zip#x",
            "https://updates.example.org/../a.zip",
            "https://updates.example.org/%2e%2e/a.zip",
            "https://updates.example.org/a%2fb.zip",
            "https://updates.example.org",
            "https://updates.example.org.evil.test/a.zip",
            "https://evil.test/updates.example.org/a.zip",
            "https://updates.example.org\\@evil.test/a.zip",
            "https://updates.example.org/a b.zip",
        ] {
            assert!(check_url(url, HOSTS).is_err(), "{url}");
        }
        assert!(check_url("https://UPDATES.example.org/a.zip", HOSTS).is_ok());
    }
    #[test]
    fn rejects_bad_metadata() {
        let sha = digest(b"x");
        assert_eq!(
            parse(&manifest("1.9.0", GOOD, 0, &sha)),
            Err(UpdateError::TooLarge)
        );
        assert_eq!(
            parse(&manifest("1.9.0", GOOD, crate::policy::MAX_BYTES + 1, &sha)),
            Err(UpdateError::TooLarge)
        );
        for bad in ["", "zz", &sha.to_uppercase(), &sha[..63]] {
            assert_eq!(
                parse(&manifest("1.9.0", GOOD, 10, bad)),
                Err(UpdateError::BadDigest)
            );
        }
        let m = manifest("1.9.0", GOOD, 10, &sha).replace("\"schema\":1", "\"schema\":2");
        assert_eq!(parse(&m), Err(UpdateError::UnsupportedSchema(2)));
        assert!(matches!(parse("{"), Err(UpdateError::ManifestInvalid(_))));
        assert!(matches!(
            parse(r#"{"schema":1}"#),
            Err(UpdateError::ManifestInvalid(_))
        ));
        assert_eq!(
            parse_manifest(&vec![b' '; MANIFEST_MAX_BYTES + 1], "1.8.0", HOSTS),
            Err(UpdateError::ManifestTooLarge)
        );
    }
    #[test]
    fn min_version_blocks_skipped_upgrades() {
        let sha = digest(b"x");
        let m = manifest("2.0.0", GOOD, 10, &sha)
            .replace("\"channel\"", "\"min_version\":\"1.9.0\",\"channel\"");
        assert_eq!(
            parse(&m),
            Err(UpdateError::TooOld {
                required: "1.9.0".into()
            })
        );
    }
    fn staged(data: &[u8]) -> (tempfile::TempDir, std::path::PathBuf, Release) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("update.part");
        fs::File::create(&p).unwrap().write_all(data).unwrap();
        let release = Release {
            version: "1.9.0".into(),
            url: GOOD.into(),
            size: data.len() as u64,
            sha256: hex32(&digest(data)).unwrap(),
        };
        (d, p, release)
    }
    #[test]
    fn verification_rejects_invalid_size_and_directory() {
        let (d, p, mut r) = staged(b"fixture");
        assert!(matches!(
            verify_file(d.path(), &r),
            Err(UpdateError::Io(_))
        ));
        r.size = 0;
        assert_eq!(verify_file(&p, &r), Err(UpdateError::TooLarge));
        r.size = u64::MAX;
        assert_eq!(verify_file(&p, &r), Err(UpdateError::TooLarge));
    }
    #[test]
    fn verifies_good_and_rejects_tampered_files() {
        let (_d, p, r) = staged(b"genuine release bytes");
        assert_eq!(verify_file(&p, &r), Ok(()));
        fs::write(&p, b"genuine release bytez").unwrap();
        assert_eq!(verify_file(&p, &r), Err(UpdateError::HashMismatch));
        fs::write(&p, b"truncated").unwrap();
        assert!(matches!(
            verify_file(&p, &r),
            Err(UpdateError::SizeMismatch { .. })
        ));
        fs::write(&p, b"genuine release bytes plus extra").unwrap();
        assert!(matches!(
            verify_file(&p, &r),
            Err(UpdateError::SizeMismatch { .. })
        ));
        assert!(matches!(
            verify_file(&p.with_extension("none"), &r),
            Err(UpdateError::Io(_))
        ));
    }
    #[test]
    fn state_moves_forward_and_failures_recover() {
        let r = Release {
            version: "1.9.0".into(),
            url: GOOD.into(),
            size: 1,
            sha256: [0; 32],
        };
        let mut s = State::Idle.next(Event::Begin);
        assert_eq!(s, State::Checking);
        s = s.next(Event::Found(r.clone())).next(Event::Start);
        assert_eq!(s, State::Downloading);
        // Out-of-order events are ignored.
        assert_eq!(s.clone().next(Event::Verified), State::Downloading);
        s = s.next(Event::Received).next(Event::Verified);
        assert_eq!(s, State::Staged);
        let failed = State::Downloading.next(Event::Error(UpdateError::HashMismatch));
        assert!(matches!(failed, State::Failed(_)));
        assert_eq!(failed.next(Event::Begin), State::Checking);
        assert_eq!(State::Staged.next(Event::Begin), State::Staged);
    }
    #[test]
    fn panel_never_offers_install_without_a_key_or_verified_file() {
        let r = Release {
            version: "1.9.0".into(),
            url: GOOD.into(),
            size: 1,
            sha256: [0; 32],
        };
        for keys in [false, true] {
            for st in [
                State::Idle,
                State::Checking,
                State::Available(r.clone()),
                State::Downloading,
                State::Verifying,
                State::Failed("x".into()),
            ] {
                assert!(!view(&st, keys).can_install);
                if !keys {
                    let paused = view(&st, false);
                    assert_eq!(paused.headline, "Updates paused");
                    assert!(!paused.can_check && !paused.can_download);
                }
            }
        }
        assert!(!view(&State::Staged, false).can_install);
        assert_eq!(view(&State::Staged, false).headline, "Updates paused");
        assert!(view(&State::Staged, true).can_install);
        assert!(!view(&State::Idle, false).can_check);
        assert_eq!(view(&State::Idle, false).headline, "Updates paused");
        assert!(!view(&State::Available(r), false).can_download);
        assert_eq!(view(&State::Idle, true).headline, "Ready to check");
        assert!(view(&State::Failed("Download stopped".into()), true)
            .detail
            .contains("Nothing was changed"));
    }
}
