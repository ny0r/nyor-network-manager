"""Inspect an Ed25519 SubjectPublicKeyInfo DER public key, offline."""
import argparse
import hashlib
from pathlib import Path

PREFIX = bytes.fromhex("302a300506032b6570032100")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("public_key_der", type=Path)
    args = parser.parse_args()
    with args.public_key_der.open("rb") as source:
        data = source.read(45)
    if len(data) != 44 or not data.startswith(PREFIX):
        parser.error("Expected a 44-byte Ed25519 public key in DER SPKI format")
    raw = data[len(PREFIX):]
    print("SPKI SHA-256:", hashlib.sha256(data).hexdigest())
    print("Raw public key:", raw.hex())
    print("Inspection only. Trust store unchanged; verify fingerprint independently.")


if __name__ == "__main__":
    main()
