import hashlib
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).with_name("inspect-public-key.py")
PREFIX = bytes.fromhex("302a300506032b6570032100")


class PublicKeyInspectionTests(unittest.TestCase):
    def inspect(self, data):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "public.der"
            path.write_bytes(data)
            result = subprocess.run(
                [sys.executable, str(TOOL), str(path)],
                capture_output=True, text=True, timeout=10,
            )
            self.assertEqual(path.read_bytes(), data)
            return result

    def test_format_and_fingerprint(self):
        raw = bytes(range(32))
        data = PREFIX + raw
        result = self.inspect(data)
        self.assertEqual(result.returncode, 0)
        self.assertIn(hashlib.sha256(data).hexdigest(), result.stdout)
        self.assertIn(raw.hex(), result.stdout)

    def test_reject_invalid_encoding(self):
        for data in (b"", PREFIX, PREFIX + bytes(31),
                     PREFIX + bytes(33), bytes(44)):
            with self.subTest(length=len(data)):
                result = self.inspect(data)
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("Raw public key:", result.stdout)


if __name__ == "__main__":
    unittest.main()
