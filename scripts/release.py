# Copyright (C) 2026 Peter Volgyesi and contributors
# SPDX-License-Identifier: GPL-3.0-only

"""Native package builder and release checks. Run from the repository root."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import plistlib
import re
import shutil
import subprocess
import tempfile

OUT = Path("dist")
MAC_APP = Path("target/macos/Turbo Rust.app")
MAC_ID = "com.volgy.turbo-rust"
PLATFORMS = {
    "linux-x86_64": ".tar.gz",
    "linux-arm64": ".tar.gz",
    "macos-arm64": ".tar.gz",
    "windows-x86_64": ".zip",
}


def run(*args):
    subprocess.run(args, check=True)


def version():
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"]
    ))
    return next(p["version"] for p in meta["packages"] if p["name"] == "turbo-rust")


def check(tag):
    v = version()
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != f"v{v}":
        raise SystemExit(f"Expected v{v}, got {tag}")
    notes = Path(f"release-notes/{tag}.md")
    text = notes.read_text(encoding="utf-8").strip()
    heading, _, body = text.partition("\n")
    if heading != f"# Turbo Rust {v}" or not body.strip():
        raise SystemExit(f"Missing heading or release notes in {notes}")
    return v


def smoke(binary, v):
    result = subprocess.check_output([binary.resolve(), "--version"], text=True)
    if result.strip() != f"turbo-rust {v}":
        raise SystemExit(f"Unexpected version in {binary}: {result}")


def build_app(work, package, v):
    app = work / MAC_APP.name
    contents = app / "Contents"
    macos = contents / "MacOS"
    macos.mkdir(parents=True)
    resources = contents / "Resources"
    resources.mkdir()
    for f in package.iterdir():
        shutil.copy2(f, macos if f.name == "turbo-rust" else resources)
    icons = work / "TurboRust.iconset"
    icons.mkdir()
    for size in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            pixels = str(size * scale)
            suffix = "@2x" if scale == 2 else ""
            run("sips", "-z", pixels, pixels, "assets/crab.png", "--out",
                icons / f"icon_{size}x{size}{suffix}.png")
    run("iconutil", "-c", "icns", icons, "-o", resources / "TurboRust.icns")
    (contents / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": MAC_ID,
        "CFBundleName": "Turbo Rust",
        "CFBundleDisplayName": "Turbo Rust",
        "CFBundlePackageType": "APPL",
        "CFBundleExecutable": "Launcher",
        "CFBundleIconFile": "TurboRust.icns",
        "CFBundleShortVersionString": v,
        "CFBundleVersion": v,
        "LSMinimumSystemVersion": "13.0",
    }))
    package_dir = Path("packaging/macos")
    run("swift", "build", "--package-path", package_dir, "-c", "release",
        "--product", "Launcher", "--force-resolved-versions")
    build = package_dir / ".build"
    shutil.copy2(build / "release/Launcher", macos / "Launcher")
    shutil.copy2(build / "checkouts/SwiftTerm/LICENSE", resources / "SwiftTerm-LICENSE")
    for binary in ("Launcher", "turbo-rust"):
        run("lipo", macos / binary, "-verify_arch", "arm64")
    # Local builds and the intermediate CI bundle use an ad hoc signature.
    run("codesign", "--force", "--sign", "-", app)
    run("codesign", "--verify", "--deep", "--strict", app)
    smoke(macos / "turbo-rust", v)
    return app


def dmg(work, app, package, v):
    contents = app / "Contents"
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    if info["CFBundleIdentifier"] != MAC_ID or info["CFBundleShortVersionString"] != v:
        raise SystemExit("Unexpected macOS bundle identifier or version")
    run("codesign", "--verify", "--deep", "--strict", app)
    for name in ("LICENSE", "RELEASE-NOTES.md"):
        if (contents / "Resources" / name).read_bytes() != (package / name).read_bytes():
            raise SystemExit(f"Mismatched {name} in app")
    # The CLI archive and the disk image must carry identical signed code.
    shutil.copy2(contents / "MacOS/turbo-rust", package / "turbo-rust")
    volume = work / "volume"
    volume.mkdir()
    shutil.copytree(app, volume / app.name)
    (volume / "Applications").symlink_to("/Applications")
    image = OUT / f"{package.name}.dmg"
    run("hdiutil", "create", "-ov", "-volname", "Turbo Rust", "-srcfolder",
        volume, "-format", "UDZO", image)
    run("hdiutil", "verify", image)


def package(name, tag, *, bundle_only=False, from_bundle=False):
    v = check(tag)
    os_name = {"darwin": "macos"}.get(platform.system().lower(), platform.system().lower())
    machine = platform.machine().lower()
    arch = {"amd64": "x86_64", "aarch64": "arm64"}.get(machine, machine)
    if name != f"{os_name}-{arch}":
        raise SystemExit(f"Refusing to label {os_name}-{arch} as {name}")
    if (bundle_only or from_bundle) and name != "macos-arm64":
        raise SystemExit("App bundles require macOS ARM64")
    exe = "turbo-rust.exe" if os_name == "windows" else "turbo-rust"
    OUT.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory() as d:
        work = Path(d)
        folder = work / f"turbo-rust-{v}-{name}"
        folder.mkdir()
        if not from_bundle:
            shutil.copy2(Path("target/release") / exe, folder / exe)
        shutil.copy2("LICENSE", folder)
        shutil.copy2(f"release-notes/{tag}.md", folder / "RELEASE-NOTES.md")
        if os_name == "macos":
            app = MAC_APP if from_bundle else build_app(work, folder, v)
            if bundle_only:
                shutil.make_archive("target/macos-bundle", "gztar", work, app.name)
                return
            dmg(work, app, folder, v)
        fmt = "zip" if os_name == "windows" else "gztar"
        archive = shutil.make_archive(str(OUT / folder.name), fmt, work, folder.name)
        shutil.unpack_archive(archive, work / "test")
        extracted = work / "test" / folder.name
        smoke(extracted / exe, v)
        for file in ("LICENSE", "RELEASE-NOTES.md"):
            if not (extracted / file).is_file():
                raise SystemExit(f"Missing {file}")
        if (extracted / exe).read_bytes() != (folder / exe).read_bytes():
            raise SystemExit(f"Executable changed in {archive}")


def checksums(tag):
    v = check(tag)
    expected = {f"turbo-rust-{v}-{p}{suffix}" for p, suffix in PLATFORMS.items()}
    expected.add(f"turbo-rust-{v}-macos-arm64.dmg")
    found = {f.name for f in OUT.iterdir() if f.name != "SHA256SUMS"}
    if found != expected:
        raise SystemExit(f"Unexpected or missing files: {found ^ expected}")
    with (OUT / "SHA256SUMS").open("w", encoding="ascii", newline="\n") as sums:
        for name in sorted(expected):
            data = (OUT / name).read_bytes()
            if not data:
                raise SystemExit(f"Empty {name}")
            print(hashlib.sha256(data).hexdigest(), name, sep="  ", file=sums)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["check", "package", "checksums"])
    parser.add_argument("tag", nargs="?")
    parser.add_argument("--platform", choices=PLATFORMS)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--bundle-only", action="store_true")
    mode.add_argument("--from-bundle", action="store_true")
    args = parser.parse_args()
    tag = args.tag or f"v{version()}"
    if args.action == "package":
        package(args.platform, tag, bundle_only=args.bundle_only, from_bundle=args.from_bundle)
    elif args.action == "check":
        check(tag)
    else:
        checksums(tag)
