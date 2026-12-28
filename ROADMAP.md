# Turbo Rust roadmap

The reference is **Turbo C++ 3.0 for DOS**, using the Alternate command set. Keep the look, keyboard sequences, mouse behavior and short edit–make–run cycle familiar. Use Cargo where the original tools depended on DOS.

## Distribution

- [x] GitHub Actions checks on macOS Apple Silicon, Windows x64 and Linux x86-64 and ARM64.
- [x] Native release archives, Apple Silicon DMG, SHA-256 checksums and versioned release notes on GitHub.
- [x] Install and upgrade through [`volgy/tap`](https://github.com/volgy/homebrew-tap).
- [x] Require Developer ID signing, notarization and Gatekeeper checks for tagged macOS releases.
- [x] Verify [v0.2.0](https://github.com/volgy/turbo-rust/releases/tag/v0.2.0), the first signed and notarized release, with Gatekeeper.

## Classic desktop

- [x] Raised OK and Cancel buttons in text prompts.
- [ ] Tab focus, input history lists and draggable dialogs.
- [x] Editor local menu on right-click and Alt+F10.
- [x] Functional scrollbars.
- [x] About dialog.
- [ ] Customizable DOS colors.
- [x] Compile window showing real progress and results.
- [ ] Options dialogs for the editor, mouse, directories and compiler settings with meaningful Rust equivalents.

## Editor

- [x] Go to line and open file at cursor.
- [ ] Find and Replace dialog.
- [x] Reopen recent files at the bottom of File.
- [ ] Insert/overwrite indicator, place markers and persistent blocks.
- [ ] Optional original two-key commands without breaking terminal shortcuts.
- [ ] Optional backup files.

## Libraries and examples

- [x] BGI arcs, ellipses, polygons, flood fill and a VGA tachometer demo.
- [ ] BGI viewports, image operations and fonts.
- [x] Turbo C++ `conio.h` keyboard and text output routines in Crt.
- [ ] Crt text windows, scrolling and line operations.
- [ ] Explore PC speaker tones, reusable Turbo Vision controls, a calculator and an ASCII table.

Check the [design notes](DESIGN.md) against the manuals before assigning original keys. Preserve a menu path for terminals that intercept them.
