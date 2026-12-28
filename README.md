<h1 align="center">Turbo Rust</h1>

<p align="center">
  <img src="assets/turbo-rust.gif" width="960" alt="Stepping through Rust code, evaluating a watch, switching stack frames and opening F1 help in Turbo Rust">
</p>

Turbo Rust is a terminal IDE for Rust inspired by Turbo C++ 3.0 for DOS. Edit a module, press **F9** to build, jump straight to a compiler error, and press **Ctrl+F9** to run. It all fits in an 80×25 terminal.

Two standalone Rust crates bring back [BGI graphics](bgi/src/lib.rs) and [Crt text mode](crt/src/lib.rs). The [design notes](DESIGN.md) trace the menus, shortcuts and project model back to the original Borland manuals. See the [roadmap](ROADMAP.md) for the remaining desktop and release work.

**Try the recording.** Open [the RPM calculator](examples/boost.rs) with `cargo run -- examples/boost.rs`. Click the left border beside `let speed = boost(rpm);`, then press **Esc D R** to debug. At the breakpoint, press **F7** and then **F8**. Choose **Esc D A**, type `rpm * gain` and press Enter. The watch should read `6400`. Press **Esc D K**, select `main` and press Enter to inspect the caller. **Esc D E** stops the session. See [debugger setup](#step-through-a-program) for LLDB requirements.

## Installation

With [Homebrew](https://github.com/volgy/homebrew-tap), install the terminal executable on Apple Silicon (macOS 13 or later) or Linux (x86-64 or ARM64). This works directly in iTerm2.

```sh
brew install --formula volgy/tap/turbo-rust
turbo-rust --version
```

Use `brew upgrade turbo-rust` to update to a newer release.

The [release downloads](https://github.com/volgy/turbo-rust/releases) include an Apple Silicon DMG and terminal archive, a Windows x64 ZIP and Linux x86-64 and ARM64 archives. Each release includes notes and SHA-256 checksums. See [the release process](RELEASING.md).

- **macOS** — Drag Turbo Rust to Applications. The app opens the IDE in Terminal. For iTerm2 use Homebrew or the `turbo-rust` executable from the terminal archive. Version 0.1.0 predates Developer ID signing and notarization, so Gatekeeper may block that download. New tagged releases require [Apple signing and notarization](RELEASING.md#macos-release-signing).
- **Windows** — Extract the ZIP and run `turbo-rust.exe` in Windows Terminal.
- **Linux** — Extract the matching archive and run `./turbo-rust`. The binaries are built on Ubuntu 24.04.

Install Rust and Cargo to build projects. Run `turbo-rust path/to/project` from a terminal to open a specific workspace. From source, use `cargo build --locked --release -p turbo-rust`.

## Take a first lap

From this repository with Rust and Cargo installed, open the graphical example in the IDE.

```sh
cargo run -- bgi/examples/scope.rs
```

1. Press **Ctrl+F9** or type **Esc R R** to run it. A native window displays a green Lissajous curve on an oscilloscope grid. Press a key in that window, then Enter in the terminal.
2. Change `(3.0, 4.0)` to `(5.0, 6.0)` and run again. The two numbers control the horizontal and vertical frequencies.
3. Replace `LIGHTGREEN` with `LIME` and press **F9**. The cursor should land on the unknown name. Read **Window → Messages** for the full compiler output. Restore the color and press **F9** again.

**Check, Make, Run, and Test save all modified windows first.** Use trusted projects. For a terminal-only example, launch `cargo run -- examples/hello.rs`. To run the graphics demo directly, use `cargo run -p bgi --example scope`.

## Step through a program

Open the [stepping example](examples/steps.rs) in the IDE.

```sh
cargo run -- examples/steps.rs
```

1. Click the left border beside `let first = double(start);` or put the cursor there and press **Ctrl+F8**. A red line marks the breakpoint.
2. Choose **Debug → Run/Continue** (**Esc D R**). The IDE saves your files and builds the selected Cargo binary or example using the dev profile. The arrow and cyan line show where LLDB stopped.
3. Press **F7** to enter `double`, **Shift+F8** to return to `main` and **F8** to step over a call. To run to another line, move the cursor there and press **F4**.
4. Press **Ctrl+F9** to continue, then **Esc D O** to see `Result = 20`. **Ctrl+F2** ends a session early.

With no session active, **F7** or **F8** starts at a conventional `fn main` and **F4** starts at the cursor. A regular **Ctrl+F9** still runs in the terminal without the debugger. Use that for interactive stdin. Debug sessions capture output and keep the source read-only until exit or reset. Breakpoints are saved by file and line number, so check them after editing. LLDB can move a breakpoint to a nearby executable line. **Debug → Output** reports moved and unresolved breakpoints.

The debugger uses [LLDB's Debug Adapter Protocol](https://lldb.llvm.org/use/lldbdap.html). On macOS, Turbo Rust looks for `lldb-dap` via `xcrun`, then on `PATH`. Set `TURBO_RUST_LLDB_DAP` to an absolute executable path to override discovery. macOS may request developer tools authorization. On other platforms the IDE looks on `PATH`. Editing and ordinary Cargo commands work without LLDB.

### Inspect a paused program

The panel below the editor shows local variables, watches and the call stack. Click a tab or choose **Debug → Locals**, **Watches** or **Call stack**. Tab cycles through the views, arrows move the selection, and Esc returns to the editor.

- In `double`, press **Ctrl+F7** or **Esc D A** and enter `value * 2`. It shows `10` on the first call. Press **Esc D W** to manage watches with Insert, F2 and Delete.
- Press **Esc D K** to inspect the stack. Select `main` and press Enter. The yellow diamond marks the caller and the cyan arrow stays on the actual stopped instruction. The locals now belong to `main`. Select frame zero to return.
- Press Enter on a row marked **▸** to browse its fields. Left goes back. A value that LLDB cannot evaluate shows an error on its own row.

Watch expressions are saved per workspace and automatically evaluated at each stop and frame selection. Use expressions without side effects. LLDB's Rust support varies by toolchain, so type names and expression syntax can differ from Rust source. The panel shows up to 64 frames and 256 variables per scope.

## Create a project inside Turbo Rust

1. Choose **File → New project** (**Esc F P**). Select **Console application**, **BGI graphics application**, **Rust library**, or **Crt text application** with the arrows or mouse.
2. Use **F3** to choose a parent folder. Select **[ Use this folder ]**, type a new project name and press **Enter**. You can also type a path such as `~/projects/scope` if the parent exists.
3. Press **Esc R R** to run the console greeting, the interactive Crt greeting, or the BGI circle demo. For a library, press **Esc R T** to run its tests.

A bare name creates a subdirectory of the current workspace. Each template uses `cargo new` with Rust 2024 and creates an independent workspace without changing a parent manifest or initializing Git. Existing destinations are refused. The BGI and Crt templates in workspace builds and release binaries copy the bundled crate and its GPLv3 license into `vendor/bgi` or `vendor/crt`. A build from the standalone IDE crate archive uses a pinned GitHub revision. The first build may need network access.

## Open your own project

```sh
cargo run -- /path/to/project
cargo run -- /path/to/project/src/main.rs
```

The argument can be a directory or an existing UTF-8 file. With no argument, Turbo Rust opens the current project. Here that means editing the IDE itself, so Run would start another IDE.

An explicit binary, library or example entry file selects that target. Otherwise the IDE looks for the nearest package's default binary, sole binary, or library. **Project → Target** lists workspace targets and opens the selected entry file. The chosen target stays selected while you edit modules. **Project → Manifest** opens the workspace manifest. Save any manifest changes before reopening the target list to refresh it.

**File → New** takes a file path relative to the workspace root or an absolute path. Its parent directory must exist. The file is created on save. With **F3**, use the arrows and Enter to visit directories and open files. Browsing leaves Cargo's working directory at the workspace root. To switch workspaces, choose **Project → Open project** (**Esc P O**) and open its `Cargo.toml`, or pick one of the last ten other workspaces from **Project → Recent projects** (**Esc P R**). If any window has edits, choose Save, Discard or Cancel.

## Edit a block

In a Rust file, type `fn main() {}`, move between the braces and press **Enter**. The editor moves the closing brace to its own line and puts the cursor on an indented line. One Undo reverses the split. This also works with parentheses and square brackets.

Put the cursor on a delimiter or just after it to highlight its partner. **Ctrl+]** or **Esc S M** jumps to the other end. Some terminals send the same code for **Ctrl+5**. Delimiters in comments, character literals and strings are ignored.

Right-click in the editor, press **Alt+F10** or use **Esc E L** for the local menu. **Esc S G** goes to a line by number. **Esc S O** opens a quoted path relative to the current file or looks for a module declared with `mod name;`. This shortcut works without a language server. Use **Esc H A** for the About dialog.

## Follow a Rust symbol

Open `cargo run -- examples/steps.rs` and put the cursor on `double` in the line starting with `let first`.

1. **F12** or **Esc S D** jumps to the function definition.
2. **Shift+F12** or **Esc S R** lists both calls. Click a row or use the arrows and Enter.
3. **Ctrl+F12** or **Esc S B** returns to the last location. Repeat to retrace your steps.

These Search commands start a local `rust-analyzer` on demand. With rustup, install it using `rustup component add rust-analyzer`, or set `TURBO_RUST_ANALYZER` to the executable. The first lookup can take a few seconds. **Esc** cancels it. Open buffers participate without saving. Navigation leaves the selected Cargo target alone.

Use a trusted workspace. The client disables build scripts, procedural macro expansion and checks on save, so generated symbols can be missing. Finish a build or reset an active debug session before starting a lookup. F1 help works independently.

## Arrange your desktop

On `main` after v0.1.0, the **File** menu lists the last five files closed in this workspace. Press **Esc F 1** to return to the most recently closed file at its previous cursor position, or choose a numbered entry with the mouse.

Open a second file with **Project → Manifest** (**Esc P M**). Try **Esc W T** to tile both editors or **Esc W A** to cascade them. Click a visible window to bring it forward. Drag its title to move it or its lower-right corner to resize it. A full-width window needs to be shrunk before it can move sideways.

For keyboard control, use **Esc W S**, move with arrows and resize with Shift+arrows. Enter accepts the layout and Esc cancels. **F5** zooms the active editor over the Messages panel and restores it on the next press.

When you exit or switch projects, Turbo Rust saves the window paths, stacking order, layout, cursor positions, breakpoints, watch expressions, Cargo target and build profile. Reopening the directory restores that desktop. An explicit file argument brings that file forward and uses the usual target selection rules. Files are read from disk and missing files are skipped. Unsaved text and undo history are never stored in the desktop.

Desktop files live in `~/.local/state/turbo-rust/` or `$XDG_STATE_HOME/turbo-rust/` if configured. They include absolute paths. Deleting a workspace's JSON file resets its desktop and removes it from recent projects.

## Mouse and trackpad

Click a menu title and then a command, or drag from the title to the command and release. The bottom shortcuts are clickable, including **Make** and **Run**.

- Click to place the cursor, drag to select, or Shift-click to extend a selection. Use the wheel or a two-finger scroll to move through the file.
- On `main` after v0.1.0, the active window shows a scrollbar on the right for long files and along the bottom for long lines. Click an arrow to move one step, click the track to move a page, or drag the square to jump.
- Click **[■]** to close a window or dialog and **[↕]** to zoom the editor. Click a file, directory or target to open it.
- Click a compiler diagnostic to jump to its source. Scroll over the diagnostic to cycle through messages. Click the Messages title for the build log.

Turbo Rust releases mouse capture when running your program and on exit. In iTerm2, [hold Option while dragging](https://iterm2.com/help/) to select terminal text for the system clipboard.

## Look up a word

In the oscilloscope example, put the cursor on `lineto` and press **F1** or **Esc H T**. The help window shows how the pen moves. Follow the `line` link to see how that call differs. Press **Left** to go back or **Esc** to resume editing.

- **F1** and **Ctrl+F1** look up the word at the cursor. You can also click **F1 Help** on the bottom row.
- **Shift+F1** or **Esc H X** opens the searchable index. Inside a topic, **F1** or **/** opens it too. Type part of a name, then use arrows and Enter or click a result.
- Click a related topic or use **Tab** and **Enter**. **Left** or **Alt+F1** returns to the previous page. Scroll with the wheel, arrows or Page Up and Page Down.
- **Esc H K** opens the keyboard reference. **Esc H I** still opens the key inspector.

The reference is bundled with the IDE and works offline. It covers common Rust syntax, types and macros, plus the BGI and Crt APIs. Lookup uses spelling alone, so a method such as `map` can have a different meaning on your type. Unknown names open the index.

## Keyboard

Press **F10** or **Esc** to activate the menu bar. Use arrows and Enter or type the red letters. **Alt** plus the menu letter opens it directly. **Esc** dismisses a menu or dialog. In the editor, tap **Esc** and then the key to substitute for **Alt**. Wait for the menu bar to highlight before pressing a function key. For example, **Esc X** exits, **Esc 2** selects window 2, and **Esc F9** checks the current target. The menu sequences below work even without function keys.

### iTerm2 on macOS

Use **Esc H I** (Help → Inspect key) and press a shortcut to see the event and its editor command. The inspector never executes the command. Esc closes it. If Option produces a symbol, the editor receives text. If nothing changes, the OS or terminal may be intercepting the key. Try [Fn or Globe](https://support.apple.com/en-la/102439) with the top row.

For physical Alt shortcuts, open [iTerm2 Settings → Profiles → Keys](https://iterm2.com/documentation-preferences-profiles-keys.html) for your profile. Set **Left Option Key** to **Esc+**, leave **Right Option Key** at **Normal** for symbols, and enable **Treat Option as Alt for special keys** if needed. Profile changes affect other applications in that profile. Turbo Rust never edits those settings.

### Shortcut reference

| Action | Shortcut | Menu sequence |
|---|---|---|
| Topic at cursor | F1 or Ctrl+F1 | Esc H T |
| Help index | Shift+F1 | Esc H X |
| Keyboard help | | Esc H K |
| Save / open | F2 / F3 or Ctrl+S / Ctrl+O | Esc F S / Esc F O |
| New project / open project | | Esc F P / Esc P O |
| Recent projects / manifest | | Esc P R / Esc P M |
| Tile / cascade | Shift+F5 / menu | Esc W T / Esc W A |
| Size/Move | Ctrl+F5 | Esc W S |
| Find / repeat | Ctrl+F / Ctrl+L | Esc S F / Esc S A |
| Local editor menu | Alt+F10 or right-click | Esc E L |
| Go to line number | | Esc S G |
| Open at cursor | Ctrl+Enter | Esc S O |
| Match bracket | Ctrl+] | Esc S M |
| Definition / references | F12 / Shift+F12 | Esc S D / Esc S R |
| Previous source location | Ctrl+F12 | Esc S B |
| Zoom / next window | F5 / F6 | Esc W Z / Esc W N |
| Close window | Alt+F3 | Esc W C |
| Select target | | Esc P T |
| Check / Make | Alt+F9 / F9 | Esc C C / Esc C M |
| Run / test package | Ctrl+F9 / menu | Esc R R / Esc R T |
| Debug / continue | Ctrl+F9 while paused | Esc D R |
| Toggle breakpoint | Ctrl+F8 | Esc D B |
| Run to cursor | F4 | Esc D C |
| Trace into / step over | F7 / F8 | Esc D T / Esc D S |
| Step out | Shift+F8 | Esc D U |
| Reset debugger | Ctrl+F2 | Esc D E |
| Debug output | | Esc D O |
| Add watch / watches | Ctrl+F7 / menu | Esc D A / Esc D W |
| Locals / call stack | menu / Ctrl+F3 | Esc D L / Esc D K |
| Previous / next diagnostic | Alt+F7 / Alt+F8 | Esc S P / Esc S N |
| Check or Make log | | Esc W M |
| User screen | Alt+F5 | Esc W U |
| Exit | Alt+X or Ctrl+Q | Esc F X |

Use **Alt+1** through **Alt+9** to select an editor by number. Shift+arrows select text. Ctrl+X/C/V use the IDE clipboard, as do Shift+Del, Ctrl+Ins and Shift+Ins. Use the terminal's paste command for text copied from another app. Ctrl+Z/Y undo and redo. **Options → Release** toggles Cargo's release profile for the current workspace.

Check and Make open a compilation window showing the last Cargo artifact, built and cached counts, elapsed time and source diagnostics. Press Esc to cancel. After success, press any key to return. A failed build jumps to the first error with a source location. The log and positions describe the last build, so rebuild after editing. Run and Test use the terminal directly, including stdin. Their diagnostics stay on the user screen.

## Crt in another Rust program

Run `cargo run -p crt --example palette` for a [16-color picker](crt/examples/palette.rs). Use the arrows to move and Esc to quit. To edit the same demo, open `cargo run -- crt/examples/palette.rs` and press **Esc R R**.

On `main` after v0.1.0, try `cargo run -p crt --example conio` for the [rainbow typewriter](crt/examples/conio.rs). The Turbo C++ routines share the same screen and keyboard buffer. Use `getch()?` for silent input, `getche()?` to echo printable characters, `kbhit()?` to poll, and `ungetch(key)?` to put one key back. Use `putch('>')?` for a character and `cputs("Hello\r\n")?` for a string.

For a project next to this checkout, add `crt = { path = "../turbo-rust/crt" }` under `[dependencies]`.

```rust
use crt::*;

fn main() -> std::io::Result<()> {
    let mut screen = initcrt()?;
    screen.textbackground(BLUE)?;
    screen.clrscr()?;
    screen.textcolor(YELLOW)?;
    screen.gotoxy(3, 2)?;
    screen.write("Press Esc to return")?;
    while screen.readkey()? != KeyCode::Esc {}
    Ok(())
}
```

Coordinates start at (1, 1). `keypressed()?` checks for input without removing the next key. Use `readkey_event()?` for modifiers. Crt requires an interactive terminal and takes over keyboard input, including Ctrl+C. Let the screen go out of scope to restore the terminal. The terminal palette controls the exact shades.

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

On `main` after v0.1.0, try `cargo run -p bgi --example tachometer`. Hold Up to accelerate the [VGA tachometer](bgi/examples/tachometer.rs), release to slow down and press Esc to exit. It combines `arc`, `ellipse`, `drawpoly`, `fillpoly` and `floodfill`. Look up any of them with F1.

## Scope

The editor uses Rust tokens for coloring, including nested comments and multiline raw strings. It re-lexes the file after an edit, which may be noticeable in large files. The debugger supports stepping, breakpoints and inspection of the stopped thread. Language server support covers definition and reference lookup. Compilation requires a Cargo project. When the terminal is too small to tile every editor, windows overlap and F6 still cycles through them. The graphics subset uses a native window, five fill styles and one bitmap font. It does not emulate DOS drivers, font files or every BGI operation.

Run `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` to check the code. The graphics tests run without a display. With rust-analyzer installed, run `cargo test live_analyzer -- --ignored` for cross-module navigation. With permission to debug a local child process, run the optional integration test using `cargo test live_lldb_steps -- --ignored`.

## License

Copyright (C) 2026 Peter Volgyesi and contributors.

Turbo Rust, [BGI](bgi/LICENSE) and [Crt](crt/LICENSE), including their examples and documentation, are licensed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`). You may redistribute and modify them under those terms. They come without warranty. In the IDE, choose **Help → License** (**Esc H L**) to read the full license offline.

Using Turbo Rust to edit or build your own code does not by itself put that code under the GPL. If you link your program with BGI or Crt and distribute the combined program, follow the GPLv3 terms, including the requirements for providing corresponding source code.

Unless you explicitly state otherwise, contributions you intentionally submit for inclusion in this project are offered under the same license.

The Turbo Rust name and [crab logo](assets/crab.png) have a separate [branding policy](BRANDING.md).
