import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).with_name("prepare-signing-message.py")


class SigningPreparationTests(unittest.TestCase):
    def run_tool(self, data, existing=None):
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "manifest"
            output = Path(directory) / "message"
            source.write_bytes(data)
            if existing is not None:
                output.write_bytes(existing)
            result = subprocess.run(
                [sys.executable, str(TOOL), str(source), str(output)],
                capture_output=True, timeout=10,
            )
            return result.returncode, output.read_bytes() if output.exists() else None

    def test_exact_bytes(self):
        data = b'{"schema":1}\r\n'
        self.assertEqual(self.run_tool(data), (0, b"NYOR-release-v1\n" + data))

    def test_size_boundary(self):
        self.assertEqual(self.run_tool(b"x" * 65536)[0], 0)
        for data in (b"", b"x" * 65537, b"SUSPENDED\n"):
            code, output = self.run_tool(data)
            self.assertNotEqual(code, 0)
            self.assertIsNone(output)

    def test_no_overwrite(self):
        code, output = self.run_tool(b"{}", b"existing")
        self.assertNotEqual(code, 0)
        self.assertEqual(output, b"existing")


if __name__ == "__main__":
    unittest.main()
