//! End to end checks of the update pipeline using a throwaway test key.
use ed25519_dalek::{Signer, SigningKey};
use nyor::{
    rollback::{Install, Recovery},
    update::{check_signed, verify_file, Check, UpdateError},
};
use sha2::{Digest, Sha256};
use std::fs;

const HOSTS: &[&str] = &["updates.example.org"];
const CURRENT: &str = "1.8.0-alpha.13";

fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}
fn public(k: &SigningKey) -> [u8; 32] {
    k.verifying_key().to_bytes()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn sign(k: &SigningKey, manifest: &[u8]) -> String {
    let mut m = b"NYOR-release-v1\n".to_vec();
    m.extend_from_slice(manifest);
    hex(&k.sign(&m).to_bytes())
}
fn manifest(version: &str, payload: &[u8]) -> String {
    format!(
        r#"{{"schema":1,"version":"{version}","url":"https://updates.example.org/nyor.zip","size":{},"sha256":"{}"}}"#,
        payload.len(),
        hex(&Sha256::digest(payload))
    )
}

#[test]
fn signed_release_flows_from_metadata_to_rollback() {
    let signer = key(7);
    let payload = b"new application bytes";
    let m = manifest("1.9.0", payload);
    let sig = sign(&signer, m.as_bytes());
    let Check::Available(release) =
        check_signed(m.as_bytes(), &sig, CURRENT, HOSTS, &[public(&signer)]).unwrap()
    else {
        panic!("expected an update")
    };

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("nyor.exe"), b"old").unwrap();
    let staged = dir.path().join("nyor.new");
    fs::write(&staged, payload).unwrap();
    verify_file(&staged, &release).unwrap();

    let install = Install::standard(dir.path(), None);
    install.apply(&staged, &release.version).unwrap();
    assert_eq!(fs::read(dir.path().join("nyor.exe")).unwrap(), payload);
    assert_eq!(install.recover().unwrap(), Recovery::RolledBack);
    assert_eq!(fs::read(dir.path().join("nyor.exe")).unwrap(), b"old");
}

#[test]
fn unsigned_forged_or_altered_metadata_is_never_parsed() {
    let (good, other) = (key(7), key(8));
    let m = manifest("1.9.0", b"x");
    let sig = sign(&good, m.as_bytes());
    let keys = [public(&good)];
    // No configured key: closed by default.
    assert_eq!(
        check_signed(m.as_bytes(), &sig, CURRENT, HOSTS, &[]),
        Err(UpdateError::NoTrustedKeys)
    );
    // Signed by someone else.
    assert_eq!(
        check_signed(
            m.as_bytes(),
            &sign(&other, m.as_bytes()),
            CURRENT,
            HOSTS,
            &keys
        ),
        Err(UpdateError::BadSignature)
    );
    // Metadata changed after signing, for example a swapped checksum or link.
    let altered = m.replace("updates.example.org", "evil.example.org");
    assert_eq!(
        check_signed(altered.as_bytes(), &sig, CURRENT, HOSTS, &keys),
        Err(UpdateError::BadSignature)
    );
    // Malformed, empty or wrong-length signatures.
    for bad in ["", "00", "zz", &sig[..127], &sig.to_uppercase()] {
        assert_eq!(
            check_signed(m.as_bytes(), bad, CURRENT, HOSTS, &keys),
            Err(UpdateError::BadSignature)
        );
    }
    // A signature for the raw bytes, without the domain prefix, is not accepted.
    let raw_sig = hex(&good.sign(m.as_bytes()).to_bytes());
    assert_eq!(
        check_signed(m.as_bytes(), &raw_sig, CURRENT, HOSTS, &keys),
        Err(UpdateError::BadSignature)
    );
}

#[test]
fn rotation_and_replay_rules() {
    let (old, new) = (key(7), key(8));
    let keys = [public(&old), public(&new)];
    let m = manifest("1.9.0", b"x");
    assert!(check_signed(
        m.as_bytes(),
        &sign(&new, m.as_bytes()),
        CURRENT,
        HOSTS,
        &keys
    )
    .is_ok());
    // A correctly signed but older release is not an update.
    let stale = manifest("1.7.0", b"x");
    assert_eq!(
        check_signed(
            stale.as_bytes(),
            &sign(&old, stale.as_bytes()),
            CURRENT,
            HOSTS,
            &keys
        ),
        Ok(Check::UpToDate)
    );
}

#[test]
fn hold_marker_stops_updates_without_a_signature() {
    assert_eq!(
        check_signed(b"SUSPENDED\n", "", CURRENT, HOSTS, &[]),
        Err(UpdateError::Suspended)
    );
}

#[test]
fn production_build_trusts_no_key_until_one_is_committed() {
    // Remove this test when the publisher adds a real public key. Until then the
    // engine must stay closed.
    assert!(nyor::update::TRUSTED_KEYS.is_empty());
}
