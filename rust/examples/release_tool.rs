//! Offline release signing helper. Run it on a machine that is not connected to the
//! build system, and never commit the seed file.
//!
//!   openssl rand -hex 32 > nyor-release.seed        # create a key once, keep offline
//!   cargo run --example release_tool -- pubkey nyor-release.seed
//!   cargo run --example release_tool -- sign nyor-release.seed release.json > release.json.sig
//!   cargo run --example release_tool -- check release.json release.json.sig <pubkey-hex>
//!
//! `pubkey` prints the 32 bytes to paste into `update::TRUSTED_KEYS`.
use ed25519_dalek::{Signer, SigningKey};
use std::{env, fs, process::exit};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex<const N: usize>(s: &str) -> [u8; N] {
    let s = s.trim();
    if s.len() != N * 2 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        eprintln!("Expected {} hex characters", N * 2);
        exit(2)
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap();
    }
    out
}
fn key(path: &str) -> SigningKey {
    let text = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Cannot read {path}: {e}");
        exit(2)
    });
    SigningKey::from_bytes(&unhex::<32>(&text))
}
fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["pubkey", seed] => {
            let bytes = key(seed).verifying_key().to_bytes();
            println!("{}", hex(&bytes));
            let list: Vec<String> = bytes.iter().map(|b| format!("0x{b:02x}")).collect();
            eprintln!("TRUSTED_KEYS entry: [{}]", list.join(", "));
        }
        ["sign", seed, manifest] => {
            let data = fs::read(manifest).unwrap_or_else(|e| {
                eprintln!("Cannot read {manifest}: {e}");
                exit(2)
            });
            let mut msg = b"NYOR-release-v1\n".to_vec();
            msg.extend_from_slice(&data);
            println!("{}", hex(&key(seed).sign(&msg).to_bytes()));
        }
        ["check", manifest, sig, pubkey] => {
            let data = fs::read(manifest).expect("manifest");
            let sig = fs::read_to_string(sig).expect("signature");
            let public = unhex::<32>(pubkey);
            match nyor::update::verify_signature(&data, &sig, &[public]) {
                Ok(()) => println!("Signature valid"),
                Err(e) => {
                    eprintln!("{e}");
                    exit(1)
                }
            }
        }
        _ => {
            eprintln!(
                "Usage: release_tool pubkey SEED | sign SEED MANIFEST | check MANIFEST SIG PUBKEY"
            );
            exit(2)
        }
    }
}
