#!/usr/bin/env python3
"""Generate and verify BSDIFF40 release patches; keep only useful deltas.

Inputs are the exact signed APKs published in the preceding release and the
new release. Names bind each patch to its source SHA-256 and target ABI.
"""

import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile

ABIS = ("arm64-v8a", "armeabi-v7a", "x86_64")


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def generate(previous, release, version):
    for abi in ABIS:
        target = release / f"hd-mobile-{version}-{abi}.apk"
        target_hash = sha256(target)
        # A previous universal install and a previous single-ABI install have
        # different bytes. Publish a patch for each supported starting file.
        for source in sorted(previous.glob("hd-mobile-*.apk")):
            if source.name.endswith("-unsigned.apk"):
                continue
            if any(source.name.endswith(f"-{other}.apk") for other in ABIS if other != abi):
                continue
            patch = release / f"hd-mobile-{version}-{abi}-from-{sha256(source)}.delta"
            subprocess.run(["hd-apk-delta", "diff", str(source), str(target), str(patch)], check=True)
            with tempfile.TemporaryDirectory() as work:
                reconstructed = Path(work) / "reconstructed.apk"
                subprocess.run(["hd-apk-delta", "apply", str(source), str(patch), str(reconstructed)], check=True)
                if sha256(reconstructed) != target_hash:
                    patch.unlink()
                    raise RuntimeError(f"Delta failed verification: {source.name} -> {target.name}")
            if patch.stat().st_size * 10 > target.stat().st_size * 9:
                print(f"Skipping delta with less than 10% savings: {source.name} -> {target.name}")
                patch.unlink()
            else:
                print(f"Verified {patch.name}: {patch.stat().st_size} / {target.stat().st_size} bytes")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("release", type=Path)
    parser.add_argument("version")
    args = parser.parse_args()
    generate(args.previous, args.release, args.version)
