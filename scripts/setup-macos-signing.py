# Copyright (C) 2026 Peter Volgyesi and contributors
# SPDX-License-Identifier: GPL-3.0-only

"""Load Turbo Rust's five macOS signing secrets from an interactive terminal."""
import base64
import getpass
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
import uuid

REPO = "volgy/turbo-rust"
ENV = "macos-signing"
ROOT = Path(__file__).resolve().parents[1]


def credential(prompt, suffix):
    raw = input(prompt).strip()
    path = Path(raw).expanduser()
    if not path.is_file():
        # Finder can paste a quoted path or escape spaces with backslashes.
        parts = shlex.split(raw)
        if len(parts) != 1:
            raise SystemExit("Enter one file path.")
        path = Path(parts[0]).expanduser()
    path = path.resolve()
    if ROOT in path.parents or path.suffix.lower() != suffix or not path.is_file():
        raise SystemExit(f"Expected a {suffix} file outside the checkout.")
    return path


def check_environment():
    api = f"repos/{REPO}/environments/{ENV}"
    def fetch(endpoint):
        return json.loads(subprocess.check_output(["gh", "api", endpoint]))
    env = fetch(api)
    policies = fetch(api + "/deployment-branch-policies")
    rules = [(rule["type"], rule["name"]) for rule in policies["branch_policies"]]
    if (not (env.get("deployment_branch_policy") or {}).get("custom_branch_policies")
            or policies["total_count"] != 1 or rules != [("tag", "v*")]):
        raise SystemExit("Expected a macos-signing environment restricted to v* tags.")


def validate(p12, password, p8):
    # Inspect the public certificate and bag types without exporting a private key.
    cert = subprocess.run(
        ["/usr/bin/openssl", "pkcs12", "-in", p12, "-passin", "stdin",
         "-info", "-nokeys", "-clcerts"],
        input=password + b"\n", capture_output=True)
    if cert.returncode or b"keybag" not in cert.stderr.lower().replace(b" ", b""):
        raise SystemExit("Check the .p12 export password and that it includes the private key.")
    info = subprocess.run(
        ["/usr/bin/openssl", "x509", "-noout", "-subject", "-checkend", "0"],
        input=cert.stdout, capture_output=True)
    if info.returncode or b"Developer ID Application:" not in info.stdout:
        raise SystemExit("Expected an unexpired Developer ID Application certificate.")
    key = subprocess.run(
        ["/usr/bin/openssl", "pkey", "-in", p8, "-noout", "-passin", "pass:"],
        input=b"", capture_output=True)
    if key.returncode:
        raise SystemExit("Cannot read the App Store Connect private key.")


def main():
    if not sys.stdin.isatty():
        raise SystemExit("Run this helper interactively in a terminal.")
    print(f"Setting GitHub secrets for {REPO} in {ENV}.")
    check_environment()
    p12 = credential("Developer ID Application .p12 path: ", ".p12")
    password = getpass.getpass("Export password (hidden): ").encode()
    if not password:
        raise SystemExit("A password-protected export is required.")
    p8 = credential("Turbo Rust App Store Connect team key .p8 path: ", ".p8")
    key_id = input("Key ID: ").strip()
    if not re.fullmatch("[A-Z0-9]{10}", key_id):
        raise SystemExit("Expected a 10-character Key ID.")
    if p8.stem.startswith("AuthKey_") and p8.stem != f"AuthKey_{key_id}":
        raise SystemExit("The Key ID does not match the .p8 filename.")
    issuer = str(uuid.UUID(input("Issuer ID: ").strip()))
    validate(p12, password, p8)
    for name, value in [
        ("BUILD_CERTIFICATE_BASE64", base64.b64encode(p12.read_bytes())),
        ("P12_PASSWORD", password),
        ("APP_STORE_CONNECT_KEY_BASE64", base64.b64encode(p8.read_bytes())),
        ("APP_STORE_CONNECT_KEY_ID", key_id.encode()),
        ("APP_STORE_CONNECT_ISSUER_ID", issuer.encode()),
    ]:
        subprocess.run(["gh", "secret", "set", name, "--repo", REPO, "--env", ENV],
                       input=value, check=True)
        print(f"Set {name}")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError, EOFError, KeyboardInterrupt) as e:
        raise SystemExit("Setup stopped. Check inputs and gh access, then rerun to set all five secrets.") from e
