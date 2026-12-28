#!/bin/bash
# Copyright (C) 2026 Peter Volgyesi and contributors
# SPDX-License-Identifier: GPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")/../.."
version=${GITHUB_REF_NAME:?Expected a release tag}
version=${version#v}
dmg="dist/turbo-rust-$version-macos-arm64.dmg"
: "${APP_STORE_CONNECT_KEY_BASE64:?}" "${APP_STORE_CONNECT_KEY_ID:?}" "${APP_STORE_CONNECT_ISSUER_ID:?}"
umask 077
tmp=$(mktemp -d "${RUNNER_TEMP:?}/turbo-rust-notary.XXXXXX")
trap 'rm -f "$tmp/key.p8"; rmdir "$tmp"' EXIT
printf '%s' "$APP_STORE_CONNECT_KEY_BASE64" | base64 -D > "$tmp/key.p8"
unset APP_STORE_CONNECT_KEY_BASE64
auth=(--key "$tmp/key.p8" --key-id "$APP_STORE_CONNECT_KEY_ID" --issuer "$APP_STORE_CONNECT_ISSUER_ID")

# Keep the submission ID in the job log even if Apple takes longer than the timeout.
id=$(xcrun notarytool submit "$dmg" "${auth[@]}" --no-progress --output-format json | jq -er '.id')
echo "Apple notarization submission: $id"
# Fetch diagnostics for a rejected submission even when wait exits nonzero.
result=0
xcrun notarytool wait "$id" "${auth[@]}" --timeout 30m --output-format json || result=$?
xcrun notarytool log "$id" "${auth[@]}" | tee target/notary-log.json
if (( result != 0 )); then exit "$result"; fi
sha=$(shasum -a 256 "$dmg" | awk '{print $1}')
jq -e --arg id "$id" --arg sha "$sha" \
    '.jobId == $id and .sha256 == $sha and .status == "Accepted"' target/notary-log.json >/dev/null
xcrun stapler staple "$dmg"
