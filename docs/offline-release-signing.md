# Offline release signing (development only)

Distribution remains suspended. This procedure does not authorize publication or installation of any binary. Do not restore or run quarantined files.

## Key custody

Use a trusted local OpenSSL 3 installation on an offline machine. Generate an encrypted Ed25519 private key outside the repository:

```sh
openssl genpkey -algorithm ED25519 -aes-256-cbc -out nyor-private.pem
openssl pkey -in nyor-private.pem -pubout -out nyor-public.pem
```

Keep the encrypted private key and its passphrase separately backed up. Never upload the private key, passphrase, or key backup to GitHub, CI, or chat. Only the public key may be shared. Review its fingerprint independently before adding the raw 32-byte public key to the Rust trust store. Leave TRUSTED_KEYS empty during the security hold.

## Release format

The detached Ed25519 signature covers the exact bytes of the ASCII context `NYOR-release-v1` followed by LF, then the unmodified manifest bytes. The signature is encoded as 128 lowercase hexadecimal characters. The manifest includes the schema, version, URL, byte size and SHA-256 digest. Test with synthetic data only during the hold.

## Release gates

Resolve the original Defender detection, review the source and build provenance, verify the final package, complete interactive Windows testing, and obtain explicit publisher approval before enabling distribution. Ed25519 metadata signing is not Windows Authenticode signing and does not establish Windows publisher reputation. A clean scan alone is not sufficient. Never disable Defender or bypass quarantine.
