# Copyright (C) 2026 Peter Volgyesi and contributors
# SPDX-License-Identifier: GPL-3.0-only

"""Pin the tap's existing formula to the latest stable Turbo Rust release."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

REPO = "volgy/turbo-rust"
FORMULA = Path("Formula/turbo-rust.rb")
PLATFORMS = ("macos-arm64", "linux-arm64", "linux-x86_64")


def pin(formula, version, hashes):
    versions = re.findall(r'^  version "([0-9]+\.[0-9]+\.[0-9]+)"$', formula, re.M)
    if len(versions) != 1:
        raise SystemExit("Expected one formula version")
    current = versions[0]
    if tuple(map(int, version.split("."))) < tuple(map(int, current.split("."))):
        raise SystemExit("Refusing to downgrade Turbo Rust")
    candidate = formula.replace(f'  version "{current}"', f'  version "{version}"', 1)
    for platform in PLATFORMS:
        # Match the URL above each checksum so moving a block cannot swap architectures.
        pattern = rf'(-{re.escape(platform)}\.tar\.gz"\n +sha256 ")[0-9a-f]{{64}}"'
        candidate, count = re.subn(pattern, rf'\g<1>{hashes[platform]}"', candidate)
        if count != 1:
            raise SystemExit(f"Expected one checksum for {platform}")
    if version == current and candidate != formula:
        raise SystemExit(f"Checksum changed for v{version}")
    return candidate


def update():
    release = json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/releases/latest"]))
    tag = release["tag_name"]
    if release["draft"] or release["prerelease"] or not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise SystemExit("Expected a stable vX.Y.Z release")
    version = tag[1:]
    assets = {a["name"]: a["digest"] for a in release["assets"] if a["state"] == "uploaded"}
    hashes = {}
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(["gh", "release", "download", tag, "--repo", REPO, "--dir", tmp,
                        "--pattern", "SHA256SUMS", "--pattern", "*.tar.gz"], check=True)
        sums = (Path(tmp) / "SHA256SUMS").read_text(encoding="ascii").splitlines()
        for platform in PLATFORMS:
            name = f"turbo-rust-{version}-{platform}.tar.gz"
            digest = hashlib.sha256((Path(tmp) / name).read_bytes()).hexdigest()
            if assets.get(name) != f"sha256:{digest}" or f"{digest}  {name}" not in sums:
                raise SystemExit(f"Checksum mismatch for {name}")
            hashes[platform] = digest
    candidate = pin(FORMULA.read_text(encoding="utf-8"), version, hashes)
    FORMULA.write_text(candidate, encoding="utf-8")
    print(version)


if __name__ == "__main__":
    update()
