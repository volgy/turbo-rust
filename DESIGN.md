# What made the Turbo workflow work?

The useful test is whether you can leave a helper module open, build the right program with one key, land on an error in another file, fix it, and run again without managing windows or shell commands. That workflow survives the move to Rust.

## The DOS desktop

The reference here is **Turbo C++ 3.0 for DOS with the Alternate command set**. The same manual includes a CUA keymap. That explains conflicting memories of shortcuts such as F3, which could open a file or repeat a search depending on the keymap. With the Native setting, DOS used Alternate. [Turbo C++ 3.0 User’s Guide, tables 2.1–2.6](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_3.0_Users_Guide_1992.pdf#page=44)

Borland arranged a system menu and File, Edit, Search, Run, Compile, Debug, Project, Options, Window and Help across the top. The bottom row described the current command or offered shortcuts. The middle held numbered windows. The active one had a double border. F10 selected the bar, Alt plus a highlighted letter opened a menu, and a second highlighted letter picked a command. Ellipses indicated a dialog. Mouse users could also click menus and status hints. [Turbo C++ menu overview](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_3.0_Users_Guide_1992.pdf#page=55) and [Turbo Pascal 7.0 User’s Guide, chapter 3](https://www.bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_7.0_Users_Guide_1992.pdf#page=31)

Turbo Rust keeps the context hints, numbered editors, modal dialogs and menu order. Window numbers stay stable as focus changes. The front editor has a double border. Tile and Cascade adapt to the terminal size, while moving a window by hand fixes its position in character cells. F5 temporarily zooms the editor over Messages. The system glyph activates the menu bar. Mouse commands use the same actions as the keyboard, with clickable regions recorded during each redraw. The Debug menu retains F4 (run to cursor), F7 (trace into), F8 (step over) and Ctrl+F8 (breakpoint). [Original debugging keys](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_3.0_Users_Guide_1992.pdf#page=46)

## Help at the cursor

[Turbo Pascal 7, chapter 4](https://www.bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_7.0_Users_Guide_1992.pdf#page=46) describes Ctrl+F1 topic lookup, Shift+F1 for the index, Tab and Enter for cross-references, and Alt+F1 to return. [Borland C++ 3.0](https://www.bitsavers.org/pdf/borland/borland_C%2B%2B_Version_3.0_Users_Guide_1991.pdf#page=133) also offered incremental index search.

Turbo Rust makes topic lookup available on plain F1 and provides Left for going back. A [built-in index](src/help/mod.rs) maps spellings to short explanations, code examples and related topics. It recognizes macro names including the exclamation mark and the `?` operator. It works with an unsaved buffer, without a compiler, a network connection or a separate documentation installation.

For semantic navigation the [Search menu](src/navigation.rs) starts a local rust-analyzer on the first lookup. The IDE waits for the [server status notification](https://rust-analyzer.github.io/book/contributing/lsp-extensions.html#server-status) before querying a new workspace. It synchronizes buffers at lookup time and converts between editor columns and UTF-16 offsets. Definition jumps and selected references share a per-workspace history of up to 100 positions. Switching projects drops both history and server.

The original [Turbo C++ 3.0 compilation status box](https://thelp.zdrojak.dev/?file=Borland+Turbo+C+3.0%2Ftchelp.json.gz&topic=456) reported line counts and available memory. Cargo provides different information. Turbo Rust shows built and cached artifacts, source diagnostics and elapsed time. A successful Make waits for a key. An error goes directly to the offending line.

## Editing Rust

The [syntax cache](src/syntax.rs) uses Rust’s lexer to color the whole buffer and pair delimiters. It tracks both character positions for editing and terminal cells for drawing. An edit invalidates the cache. Scrolling and moving the cursor reuse it. The same pairs drive the matching-bracket command and the indentation inserted between empty delimiters. These features work without a language server.

## Files, directories and Make

Turbo C++ could start with a single source file or a project. A lone `.PRJ` in the current directory could be picked up automatically. Opening a project changed the DOS working directory, which made relative paths portable but fragile if you changed directories again. File browsing, project membership and the layout of editor windows were distinct concerns. [Startup options](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_3.0_Users_Guide_1992.pdf#page=39) and [configuration and project files, pp. 33–35](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_3.0_Users_Guide_1992.pdf#page=52)

| DOS responsibility | Rust decision |
|---|---|
| Binary `.PRJ` held the build inputs, paths, tool options and dependency cache. The Project menu added or removed items. | Cargo owns packages, targets, flags and dependencies. Ask [Cargo metadata](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html) for entry points. Rust module declarations determine which other sources participate. |
| `.DSK` remembered layout, file positions, histories, watches and breakpoints. | Keep [desktop files](src/desktop.rs) under user state, keyed by workspace path. Restore the selected Cargo target, build profile, breakpoints, editor paths, layout and cursors. Reload text from disk. |
| `TCCONFIG.TC` carried global editor settings, key bindings and preferences. | Start with one familiar keyboard layout. Add user settings only where terminal differences warrant them. |
| Turbo Pascal's primary file let Make and Build operate on the main program while a unit was active. | Pin one package and target until the user changes it. This is especially useful when several executables share a library. |

The Pascal model is the better fit here. Its [primary file](https://www.bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_7.0_Users_Guide_1992.pdf#page=83) gave the programmer a stable choice of program, and [Make checked unit dependencies](https://www.bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_7.0_Users_Guide_1992.pdf#page=59). For example, editing `bgi/src/lib.rs` while the scope is selected should still run the scope.

| Original action | Prototype behavior |
|---|---|
| Alt+F9 compiled the active C++ module to an object. | [Cargo check](https://doc.rust-lang.org/cargo/commands/cargo-check.html) checks the selected target. A Rust module can depend on its crate root, parent, features and generated code. Compiling the open file in isolation would give misleading errors. |
| F9 made the program by recompiling changed inputs and linking as needed. | [Cargo build](https://doc.rust-lang.org/cargo/commands/cargo-build.html) handles freshness and linking. |
| Build All forced a rebuild. | Omitted. Cargo's `--all-targets` changes scope. Automatically cleaning the workspace would throw away shared build artifacts. |
| Ctrl+F9 ran the program. Alt+F5 showed its output. | [Cargo run](https://doc.rust-lang.org/cargo/commands/cargo-run.html) gets the terminal. User Screen leaves the alternate screen to show terminal history. Run → Test invokes package tests. |
| Alt+F7 and Alt+F8 navigated compiler messages. | Read [Cargo JSON messages](https://doc.rust-lang.org/cargo/reference/external-tools.html) and use rustc's primary source span. Keep the rendered explanation in the log. |

**File → New project** creates a [Cargo project](src/create.rs) in a temporary workspace. This keeps Cargo from registering a new project in an unrelated parent workspace. The result has its own `[workspace]` and can move independently. The BGI and Crt templates supply a small example and its library. **Project → Open project** and **Recent projects** switch workspaces after resolving unsaved edits.

The prototype uses Ratatui and a text area widget. It calls the installed Cargo executable with arguments, and it never writes a duplicate project description. [Project discovery and diagnostics](src/project.rs) are independent of [screen rendering](src/ui.rs).

## Source debugging

The [debugger](src/debug/mod.rs) launches the binary or example named in Cargo's JSON artifact message. This respects the user's target directory and works when a different module is active. Debug builds use Cargo's dev profile and leave the user's Release setting alone.

The [LLDB adapter](https://lldb.llvm.org/use/lldbdap.html) communicates over [DAP on standard input and output](https://microsoft.github.io/debug-adapter-protocol/overview). A reader thread delivers events to the editor. A stop requests the stack of the stopped thread, opens the top frame's source file and highlights its line. The debugger owns its child process until normal exit, reset or IDE shutdown.

DAP replaces the whole set of breakpoints in a file at a time. Run to Cursor merges a temporary line with the saved set, waits for confirmation, then restores the saved set on the next stop. Only user breakpoints go into desktop state. A normal Run keeps direct terminal input available for console programs.

[Turbo Pascal 5.0's Debug menu](https://bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_5.0_Users_Guide_1989.pdf#page=174) paired Ctrl+F7 with Add Watch and Ctrl+F3 with Call Stack. Turbo Rust keeps both commands accessible from the menu because some terminals intercept modified function keys. Its [inspector](src/debug/inspect.rs) separates the selected frame from the stopped instruction. On a frame change it discards pending lookups and asks LLDB for that frame's locals and watch values. Desktop files store expressions, never runtime values or adapter handles.

## The bundled libraries

Borland offered several useful layers. Turbo Pascal's **Crt** covered console routines, **Graph** offered graphics, and **Turbo Vision** supplied a framework for text-mode applications. Turbo C++ also offered streams and container classes. Edition mattered. The Borland C++ 3.0 manual marks the Turbo Vision linker option as Borland C++ only. [Pascal units](https://bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_6.0_Users_Guide_1990.pdf#page=67), [Turbo C++ features](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_3.0_Users_Guide_1992.pdf#page=21), [Borland C++ libraries](https://bitsavers.org/pdf/borland/borland_C%2B%2B/Borland_C%2B%2B_Version_3.0_Users_Guide_1991.pdf#page=116)

BGI's appeal was how little you needed to know before drawing. The [original library examples](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_Library_Reference_1990.pdf#page=41) initialize graphics, set drawing state, draw shapes, wait for a key and close. The Rust crate preserves that sequence and familiar spellings. The implementation uses embedded-graphics primitives and a minifb window. No Borland binaries or fonts are needed.

The [arc](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_Library_Reference_1990.pdf#page=29) and [ellipse](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_Library_Reference_1990.pdf#page=117) angles start at three o’clock and increase counterclockwise. A slice of coordinate pairs replaces the count and pointer for [filled polygons](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_Library_Reference_1990.pdf#page=158). [Flood fill](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_Library_Reference_1990.pdf#page=163) stops at the specified border color. It tracks visited pixels separately so fill patterns can reuse the background.

The main adaptations are an owned graphics context, typed colors, `Result` for window errors, and explicit frame presentation. The background setting takes effect on clearing. `bar` uses the fill without drawing an outline. Patterns approximate the old styles.

The [Crt unit in Turbo Pascal 7](https://bitsavers.org/pdf/borland/turbo_pascal/Turbo_Pascal_Version_7.0_Language_Guide_1992.pdf#page=155) maps well to a modern terminal. Our [Crt crate](crt/src/lib.rs) keeps one-based coordinates, immediate input, and the sixteen color names in DOS order. As in [KeyPressed](https://turbopascal.nl/docs/Turbo_Pascal_Version_7.0_Programmers_Reference_1992.pdf#page=110), checking twice leaves a key available for the next read. [Extended keys](https://turbopascal.nl/docs/Turbo_Pascal_Version_7.0_Programmers_Reference_1992.pdf#page=146) arrive as one Rust enum value. A screen owns the terminal for its lifetime. This subset leaves out hardware-specific video modes, direct video memory access, and the PC speaker.

The [Turbo C++ Library Reference](https://bitsavers.org/pdf/borland/turbo_c/Turbo_C%2B%2B_Library_Reference_1990.pdf#page=91) describes the `conio.h` routines. Both naming conventions use the same terminal owner. The Rust `getch` returns one `KeyCode` even for function keys. `kbhit` retains the original event, including modifiers, and `ungetch` can place one key ahead of it. The [rainbow typewriter](crt/examples/conio.rs) uses `getche` for immediate feedback and explicit carriage return and line feed in `cputs`.

A small Crt program needs little setup. For larger applications, the IDE already uses Ratatui for many of the jobs Turbo Vision handled. A reusable library of menus and dialogs would make sense once a second application needs them. Rust's standard library already covers the everyday file, stream and collection routines.
