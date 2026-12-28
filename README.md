<p align="center">
  <img src="assets/turbo-rust.png" width="144" height="144" alt="Orange pixel crab with a cyan terminal prompt">
</p>

<h1 align="center">Turbo Rust</h1>

Turbo Rust is a terminal IDE for Rust inspired by the DOS versions of Turbo C++ and Turbo Pascal. Edit a module, press **F9** to build, jump straight to a compiler error, and press **Ctrl+F9** to run. It all fits in an 80×25 terminal.

The prototype includes a standalone [BGI graphics crate](bgi/src/lib.rs) for drawing in 16 colors. The [design notes](DESIGN.md) trace the menus, shortcuts and project model back to the original Borland manuals.

## Take a first lap

From this repository with Rust and Cargo installed, open the graphical example in the IDE.

```sh
cargo run -- bgi/examples/scope.rs
```

1. Press **Ctrl+F9** or type **Esc R R** to run it. A native window displays a green Lissajous curve on an oscilloscope grid. Press a key in that window, then Enter in the terminal.
2. Change `(3.0, 4.0)` to `(5.0, 6.0)` and run again. The two numbers control the horizontal and vertical frequencies.
3. Replace `LIGHTGREEN` with `LIME` and press **F9**. The cursor should land on the unknown name. Read **Window → Messages** for the full compiler output. Restore the color and press **F9** again.

**Check, Make, Run, and Test save all modified windows first.** Use trusted projects. For a terminal-only example, launch `cargo run -- examples/hello.rs`. To run the graphics demo directly, use `cargo run -p bgi --example scope`.

## Open your own project

```sh
cargo run -- /path/to/project
cargo run -- /path/to/project/src/main.rs
```

The argument can be a directory or an existing UTF-8 file. With no argument, Turbo Rust opens the current project. Here that means editing the IDE itself, so Run would start another IDE.

An explicit binary, library or example entry file selects that target. Otherwise the IDE looks for the nearest package's default binary, sole binary, or library. **Project → Target** lists workspace targets and opens the selected entry file. The chosen target stays selected while you edit modules. **Project → Manifest** opens the workspace manifest. Save any manifest changes before reopening the target list to refresh it.

**File → New** takes a file path relative to the workspace root or an absolute path. Its parent directory must exist. The file is created on save. With **F3**, use the arrows and Enter to visit directories and open files. Browsing leaves Cargo's working directory at the workspace root. Start another session to switch workspaces.

## Mouse and trackpad

Click a menu title and then a command, or drag from the title to the command and release. The bottom shortcuts are clickable, including **Make** and **Run**.

- Click to place the cursor, drag to select, or Shift-click to extend a selection. Use the wheel or a two-finger scroll to move through the file.
- Click **[■]** to close a window or dialog and **[↕]** to zoom the editor. Click a file, directory or target to open it.
- Click a compiler diagnostic to jump to its source. Scroll over the diagnostic to cycle through messages. Click the Messages title for the build log.

Turbo Rust releases mouse capture when running your program and on exit. In iTerm2, [hold Option while dragging](https://iterm2.com/help/) to select terminal text for the system clipboard.

## Keyboard

Press **F10** or **Esc** to activate the menu bar. Use arrows and Enter or type the red letters. **Alt** plus the menu letter opens it directly. **Esc** dismisses a menu or dialog. In the editor, tap **Esc** and then the key to substitute for **Alt**. Wait for the menu bar to highlight before pressing a function key. For example, **Esc X** exits, **Esc 2** selects window 2, and **Esc F9** checks the current target. The menu sequences below work even without function keys.

### iTerm2 on macOS

Use **Esc H I** (Help → Inspect key) and press a shortcut to see the event and its editor command. The inspector never executes the command. Esc closes it. If Option produces a symbol, the editor receives text. If nothing changes, the OS or terminal may be intercepting the key. Try [Fn or Globe](https://support.apple.com/en-la/102439) with the top row.

For physical Alt shortcuts, open [iTerm2 Settings → Profiles → Keys](https://iterm2.com/documentation-preferences-profiles-keys.html) for your profile. Set **Left Option Key** to **Esc+**, leave **Right Option Key** at **Normal** for symbols, and enable **Treat Option as Alt for special keys** if needed. Profile changes affect other applications in that profile. Turbo Rust never edits those settings.

### Shortcut reference

| Action | Shortcut | Menu sequence |
|---|---|---|
| Keyboard help | F1 | Esc H K |
| Save / open | F2 / F3 or Ctrl+S / Ctrl+O | Esc F S / Esc F O |
| Find / repeat | Ctrl+F / Ctrl+L | Esc S F / Esc S A |
| Zoom / next window | F5 / F6 | Esc W Z / Esc W N |
| Close window | Alt+F3 | Esc W C |
| Select target | | Esc P T |
| Check / Make | Alt+F9 / F9 | Esc C C / Esc C M |
| Run / test package | Ctrl+F9 / menu | Esc R R / Esc R T |
| Previous / next diagnostic | Alt+F7 / Alt+F8 | Esc S P / Esc S N |
| Check or Make log | | Esc W M |
| User screen | Alt+F5 | Esc W U |
| Exit | Alt+X or Ctrl+Q | Esc F X |

Use **Alt+1** through **Alt+9** to select an editor by number. Shift+arrows select text. Ctrl+X/C/V use the IDE clipboard, as do Shift+Del, Ctrl+Ins and Shift+Ins. Use the terminal's paste command for text copied from another app. Ctrl+Z/Y undo and redo. **Options → Release** toggles Cargo's release profile for this session.

Check and Make run in the background. While editing, a failed build jumps to the first error with a source location. The log and positions describe the last build, so rebuild after editing. Run and Test use the terminal directly, including stdin. Their diagnostics stay on the user screen.

## BGI in another Rust program

Add the local crate to the application's `Cargo.toml`, adjusting the path.

```toml
[dependencies]
bgi = { path = "../turbo-rust/bgi" }
```

```rust
use bgi::*;

fn main() -> Result<(), Error> {
    let mut g = initgraph()?;
    g.setbkcolor(BLUE);
    g.cleardevice();
    g.setcolor(YELLOW);
    g.circle(320, 240, 100);
    g.outtextxy(240, 380, "Press a key to exit");
    g.getch()?;
    Ok(())
}
```

The origin is at the top left. The last pixel is (639, 479). Use `setcolor` for outlines and text, `setfillstyle` for fills. `moveto` and `lineto` update the pen position. `line` leaves it alone. Shapes include `rectangle`, `circle`, `bar`, and `fillellipse`. Use `putpixel` and `getpixel` for individual pixels.

Create the window on the main thread. For a still image, `getch()?` displays it until a key is down or the window closes. For animation, draw a frame, call `present()?`, and stop when it returns false. `is_key_down(Key::Escape)` checks input. Dropping the graphics object closes the window. The [oscilloscope example](bgi/examples/scope.rs) demonstrates all 16 palette colors.

For a drawing example, open `cargo run -- bgi/examples/sketch.rs` and click **Run**, or launch it directly with `cargo run -p bgi --example sketch`. Drag to draw, press Space to clear, and Esc to quit. After each `present()?`, `mouse_position()` gives a pixel coordinate or `None` outside the window. Query buttons with `is_mouse_down(MouseButton::Left)`.

## Scope

This first pass shows one editor at a time. It has simple line-based Rust coloring, keyboard and mouse controls, and an in-memory session. There is no debugger, language server, desktop restoration, or standalone-file compilation. The graphics subset uses a native window, five fill styles and one bitmap font. It does not emulate DOS drivers, font files or every BGI operation.

Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` to check the code. The graphics tests run without a display.

## License

You may use Turbo Rust and the BGI crate, including their examples and documentation, under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option.

Unless you explicitly state otherwise, contributions you intentionally submit for inclusion in this project are offered under both licenses on the same terms.

The Turbo Rust name and [crab logo](assets/turbo-rust.png) have a separate [branding policy](BRANDING.md).
