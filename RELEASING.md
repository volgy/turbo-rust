# Releasing Turbo Rust

The [GitHub workflow](.github/workflows/ci.yml) builds on native macOS ARM64, Windows x86-64 and Linux x86-64 and ARM64 runners. Pull requests and main pushes run formatting, Clippy, workspace tests and all-target builds. The interactive LLDB and rust-analyzer tests are opt-in locally.

1. Set the IDE version in `Cargo.toml` and refresh `Cargo.lock` with `cargo check`. The companion crates have their own versions.
2. Write `release-notes/vX.Y.Z.md`. Use the heading `# Turbo Rust X.Y.Z` and include the changes, installation instructions and known limitations. Run `python3 scripts/release.py check vX.Y.Z` and review the release commit on main.
3. Run `gh workflow run ci.yml --ref main` for a rehearsal. Check the **release** artifact from that run. This builds all downloads without publishing.
4. After the checks pass, tag that exact commit with an annotated `vX.Y.Z` tag and push the tag. Do not move a published tag.
5. Review the GitHub release and verify the published downloads with `shasum -a 256 -c SHA256SUMS` from the download directory.

A tag must match the IDE version and have its own notes. Each runner executes the extracted binary and checks its version. The macOS runner builds the native window with Swift Package Manager (Swift 6.2 or later) and the [pinned SwiftTerm dependency](packaging/macos/Package.resolved). Both rehearsal and signed builds run the launcher from a read-only DMG. The window test opens a temporary Cargo project, builds it, edits the source and checks the save prompt on close. Assembly requires all five packages. Only the publish job receives write access to this repository. It uploads to a draft and then publishes. A failed upload can be retried against the draft. Published releases are never overwritten.

## macOS release signing

Tag pushes run `sign-macos` on a fresh Apple Silicon runner after all native jobs pass. Local packages and manual CI rehearsals use ad hoc signatures and need no Apple credentials. The published v0.1.0 downloads predate this process.

The native job passes the tested app to the signing job as `macos-bundle`. CI signs the CLI (`com.volgy.turbo-rust.cli`) and app (`com.volgy.turbo-rust`) with Hardened Runtime and secure timestamps. It packages both downloads and signs the DMG (`com.volgy.turbo-rust.dmg`). Each signing step uses a temporary keychain. Only the notarization step receives the App Store Connect credentials.

CI submits the DMG to Apple, checks the accepted submission ID and SHA-256 against the submitted image, and staples the ticket. It validates the ticket, checks Gatekeeper, and compares the executable in the mounted image with the CLI in the Homebrew archive. The DMG carries the ticket. The standalone CLI uses the same signed binary and is checked for notarization separately. Any failure blocks publishing and the Homebrew update.

### Configure or rotate credentials

In [GitHub's macos-signing environment](https://github.com/volgy/turbo-rust/settings/environments), allow only **Tag** matching `v*`. Restrict tag creation to trusted maintainers and review the tagged workflow and scripts before pushing. Anyone who can push a matching tag can run code with the environment secrets.

Use the same password-protected Developer ID Application export as Sigmund. In [App Store Connect](https://developer.apple.com/help/app-store-connect/get-started/app-store-connect-api), open **Users and Access → Integrations → Team Keys** and generate a separate key named **Turbo Rust** with Developer access. Team key permissions apply across the team’s apps. Save the private key securely when downloaded. Keep both credential files outside the checkout.

Set each secret in the `macos-signing` environment through GitHub Settings or the GitHub CLI. For the password and IDs, run `gh secret set SECRET_NAME --repo volgy/turbo-rust --env macos-signing` and enter the value at the prompt. For either file on macOS, pipe `base64 -i /path/to/file` into the same command. Replace `SECRET_NAME` with the corresponding name below. Avoid rotating credentials during a release.

| Environment secret | Value |
|---|---|
| `BUILD_CERTIFICATE_BASE64` | Base64 of the Developer ID Application `.p12` containing the certificate and private key |
| `P12_PASSWORD` | Export password |
| `APP_STORE_CONNECT_KEY_BASE64` | Base64 of the dedicated Turbo Rust team key `.p8` |
| `APP_STORE_CONNECT_KEY_ID` | Key ID for the new team key |
| `APP_STORE_CONNECT_ISSUER_ID` | Issuer ID from the team's App Store Connect page |

Check the names with `gh secret list --repo volgy/turbo-rust --env macos-signing`. The first tagged build exercises the real Apple credentials. For a rejection, inspect the submission ID and issues in the job log. Apple may still be processing a timed-out submission. Rerunning the signing job submits a new image. Rerun within two days while the intermediate bundle is available, or rerun all jobs for that tag.

## Homebrew

After publishing a stable release, CI calls the [Homebrew workflow](.github/workflows/homebrew.yml). It checks the latest stable archives against both GitHub's asset digests and `SHA256SUMS`. The same candidate formula must pass installation and `brew test` on Apple Silicon and both Linux architectures before the workflow pushes `Formula/turbo-rust.rb` to [volgy/homebrew-tap](https://github.com/volgy/homebrew-tap).

The manual rehearsal on `main` runs the same Homebrew workflow against the latest published stable release. It checks SSH authentication with a dry-run push and leaves the tap unchanged.

To retry independently, run `gh workflow run homebrew.yml --ref main`. A failed Homebrew update leaves the GitHub release available. The workflow refuses downgrades, changed checksums for the same version and concurrent edits to the formula. Changes to other packages are preserved.

The `homebrew` environment allows branch `main` and tags matching `v*`. Its `TAP_DEPLOY_KEY` secret holds the private half of a dedicated write-enabled deploy key on `volgy/homebrew-tap`. Only the final update job uses the key. It can write to the entire tap, so keep it separate from Apple signing credentials and review workflow changes before merging or tagging.
