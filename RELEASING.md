# Releasing Turbo Rust

The [GitHub workflow](.github/workflows/ci.yml) builds on native macOS ARM64, Windows x86-64 and Linux x86-64 and ARM64 runners. Pull requests and main pushes run formatting, Clippy, workspace tests and all-target builds. The interactive LLDB and rust-analyzer tests are opt-in locally.

1. Set the IDE version in `Cargo.toml` and refresh `Cargo.lock` with `cargo check`. The companion crates have their own versions.
2. Write `release-notes/vX.Y.Z.md`. Use the heading `# Turbo Rust X.Y.Z` and include the changes, installation instructions and known limitations. Run `python3 scripts/release.py check vX.Y.Z` and review the release commit on main.
3. Run `gh workflow run ci.yml --ref main` for a rehearsal. Check the **release** artifact from that run. This builds all downloads without publishing.
4. After the checks pass, tag that exact commit with an annotated `vX.Y.Z` tag and push the tag. Do not move a published tag.
5. Review the GitHub release and verify the published downloads with `shasum -a 256 -c SHA256SUMS` from the download directory.

A tag must match the IDE version and have its own notes. Each runner executes the extracted binary and checks its version. The macOS runner additionally builds the Terminal launcher and verifies the DMG. Assembly requires all five packages. Only the final tag job receives write access. It uploads to a draft and then publishes. A failed upload can be retried against the draft. Published releases are never overwritten.

The macOS app is ad-hoc sealed for Apple Silicon. Developer ID signing and notarization are pending. No signing credentials are required by this workflow.

## Homebrew

The [tap workflow](https://github.com/volgy/homebrew-tap/actions/workflows/turbo-rust.yml) checks for a newer stable release daily. It verifies archive checksums against GitHub asset digests, then installs and tests the proposed formula on Apple Silicon and both Linux architectures. Only a successful run can commit the tested formula to the tap. Each repository uses its own GitHub token.

To start the check immediately after publishing, run

```sh
gh workflow run turbo-rust.yml --repo volgy/homebrew-tap --ref main
```
