"""Prepare exact NYOR signing bytes for offline review; never signs or publishes."""
import argparse
from pathlib import Path

MAX_BYTES = 64 * 1024
CONTEXT = b"NYOR-release-v1\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.manifest.open("rb") as source:
        data = source.read(MAX_BYTES + 1)
    if not data or len(data) > MAX_BYTES:
        parser.error("Manifest must contain 1 to 65536 bytes")
    if data.startswith(b"SUSPENDED"):
        parser.error("Distribution hold marker must not be signed")
    with args.output.open("xb") as destination:
        destination.write(CONTEXT + data)
    print("Offline signing message prepared; no signature or release created.")


if __name__ == "__main__":
    main()
