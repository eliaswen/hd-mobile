"""Exercise the actual release encoder, decoder and artifact selection."""
import os
from pathlib import Path
import tempfile
import unittest

from release_deltas import ABIS, generate, sha256


class ReleaseDeltas(unittest.TestCase):
    def test_universal_and_matching_architecture_bases(self):
        with tempfile.TemporaryDirectory() as work:
            previous = Path(work) / "previous"
            release = Path(work) / "release"
            previous.mkdir()
            release.mkdir()
            base = os.urandom(8192)
            universal = previous / "hd-mobile-1.0.0.apk"
            universal.write_bytes(base * 3)
            for i, abi in enumerate(ABIS):
                (previous / f"hd-mobile-1.0.0-{abi}.apk").write_bytes(base + bytes([i]))
                (release / f"hd-mobile-2.0.0-{abi}.apk").write_bytes(base + b"updated" + bytes([i]))
            (previous / "hd-mobile-dev-unsigned.apk").write_bytes(b"not a supported base")
            generate(previous, release, "2.0.0")
            patches = list(release.glob("*.delta"))
            self.assertEqual(len(patches), 6)
            for abi in ABIS:
                for source in [universal, previous / f"hd-mobile-1.0.0-{abi}.apk"]:
                    patch = release / f"hd-mobile-2.0.0-{abi}-from-{sha256(source)}.delta"
                    self.assertTrue(patch.is_file())
                    self.assertEqual(patch.read_bytes()[:8], b"BSDIFF40")

    def test_omits_patches_without_useful_savings_and_supports_first_release(self):
        with tempfile.TemporaryDirectory() as work:
            previous = Path(work) / "previous"
            release = Path(work) / "release"
            previous.mkdir()
            release.mkdir()
            for abi in ABIS:
                (release / f"hd-mobile-2.0.0-{abi}.apk").write_bytes(os.urandom(1024))
            generate(previous, release, "2.0.0")
            self.assertEqual(list(release.glob("*.delta")), [])
            (previous / "hd-mobile-1.0.0.apk").write_bytes(os.urandom(1024))
            generate(previous, release, "2.0.0")
            self.assertEqual(list(release.glob("*.delta")), [])


if __name__ == "__main__":
    unittest.main()
