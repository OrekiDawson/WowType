import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class ConversionTest(unittest.TestCase):
    def test_rejects_paths_outside_output_directory(self):
        script = Path(__file__).with_name("chime2wt.py")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "source.tsv"
            output = root / "output"
            victim = root / "victim.tsv"
            victim.write_text("unchanged", encoding="utf-8")

            source.write_text("normal\tfull\tapp\t\tni\t你\n", encoding="utf-8")
            subprocess.run([sys.executable, str(script), str(source), str(output)], check=True)
            self.assertTrue((output / "normal.tsv").is_file())

            source.write_text("../victim\tfull\tapp\t\tni\t你\n", encoding="utf-8")
            result = subprocess.run([sys.executable, str(script), str(source), str(output)], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(victim.read_text(encoding="utf-8"), "unchanged")

            source.write_text("link\tfull\tapp\t\tni\t你\n", encoding="utf-8")
            try:
                (output / "link.tsv").symlink_to(victim)
            except (OSError, NotImplementedError):
                return
            result = subprocess.run([sys.executable, str(script), str(source), str(output)], capture_output=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(victim.read_text(encoding="utf-8"), "unchanged")


if __name__ == "__main__":
    unittest.main()
