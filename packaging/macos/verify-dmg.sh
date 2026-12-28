#!/bin/bash
# Copyright (C) 2026 Peter Volgyesi and contributors
# SPDX-License-Identifier: GPL-3.0-only
# Verify the shipped copy too. Finder metadata can invalidate a signed bundle.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(plutil -extract CFBundleShortVersionString raw "target/macos/Turbo Rust.app/Contents/Info.plist")
dmg="dist/turbo-rust-$version-macos-arm64.dmg"
case ${1-} in
    ''|--notarized) ;;
    *) echo "Usage: $0 [--notarized]" >&2; exit 2 ;;
esac
hdiutil verify "$dmg"
if [ "${1-}" = --notarized ]; then
    codesign --verify --strict "$dmg"
    xcrun stapler validate "$dmg"
    spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
fi

volume=$(mktemp -d)
trap 'rmdir "$volume"' EXIT
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$volume" "$dmg"
trap 'hdiutil detach "$volume" && rmdir "$volume"' EXIT
test "$(readlink "$volume/Applications")" = /Applications
app="$volume/Turbo Rust.app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = com.volgy.turbo-rust
test "$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")" = "$version"
cmp "release-notes/v$version.md" "$app/Contents/Resources/RELEASE-NOTES.md"
cmp LICENSE "$app/Contents/Resources/LICENSE"
codesign --verify --deep --strict "$app"
cli="$app/Contents/MacOS/turbo-rust"
archive="turbo-rust-$version-macos-arm64"
tar -xzOf "dist/$archive.tar.gz" "$archive/turbo-rust" | cmp - "$cli"
test "$("$cli" --version)" = "turbo-rust $version"
if [ "${1-}" = --notarized ]; then
    spctl --assess --type execute --verbose=2 "$app"
    codesign --verify --strict --check-notarization "$cli"
fi
test -s "$app/Contents/Resources/SwiftTerm-LICENSE"
"$app/Contents/MacOS/Launcher" --smoke-test
