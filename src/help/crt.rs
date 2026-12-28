// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use super::{Topic, topic};

pub(super) const TOPICS: &[Topic] = &[
    topic(
        "crt Crt initcrt",
        "Open one interactive terminal screen. Return std::io::Result<()> from main. Dropping the screen restores the terminal.",
        "use crt::*;\nlet mut screen = initcrt()?;\nscreen.write(\"Press a key\")?;\nscreen.readkey()?;",
        &["gotoxy", "textcolor", "readkey"],
    ),
    topic(
        "gotoxy size write",
        "Position the cursor in terminal cells, starting at (1, 1). size returns the current width and height. write displays text immediately.",
        "let (w, h) = screen.size()?;\nscreen.gotoxy(1, h)?;\nscreen.write(w)?;",
        &["initcrt", "clreol", "textcolor"],
    ),
    topic(
        "clrscr clreol",
        "Clear the screen with the current background and move to (1, 1). clreol clears only from the cursor to the end of the line.",
        "screen.textbackground(BLUE)?;\nscreen.clrscr()?;\nscreen.write(\"Welcome!\")?;",
        &["gotoxy", "textbackground"],
    ),
    topic(
        "textcolor textbackground",
        "Select foreground and background colors for future output. Use clrscr to fill the screen with the new background. Terminal themes can change the shades.",
        "screen.textcolor(YELLOW)?;\nscreen.textbackground(BLUE)?;\nscreen.write(\"Turbo Rust\")?;",
        &["clrscr", "normvideo", "PALETTE"],
    ),
    topic(
        "normvideo highvideo lowvideo",
        "Switch to a bright or dim foreground. normvideo restores light gray on black.",
        "screen.textcolor(RED)?;\nscreen.highvideo()?;\nscreen.write(\"Bright red\")?;\nscreen.normvideo()?;",
        &["textcolor", "write"],
    ),
    topic(
        "cputs putch",
        "Write a string or one character in the current colors. cputs adds no newline. Use \\r\\n to start at the left edge of the next row.",
        "screen.cputs(\"Name\\r\\n\")?;\nscreen.putch('>')?;",
        &["gotoxy", "getche", "textcolor"],
    ),
    topic(
        "getche ungetch kbhit",
        "Crt getch reads a KeyCode silently. getche echoes printable characters. kbhit checks without waiting. ungetch puts one key back for the next read.",
        "if screen.kbhit()? {\n    let key = screen.getch()?;\n    screen.ungetch(key)?;\n}\nlet key = screen.getche()?;",
        &["readkey", "keypressed", "cputs"],
    ),
    topic(
        "readkey KeyCode",
        "Wait for a single key without pressing Enter. Match characters, arrows and special keys directly. Use readkey_event to inspect modifiers.",
        "while screen.readkey()?\n    != KeyCode::Esc {}",
        &["kbhit", "readkey_event", "getche"],
    ),
    topic(
        "readkey_event KeyEvent KeyModifiers",
        "Read the key and its modifiers. With Crt active, Ctrl+C is a keystroke. Give your program a way to exit.",
        "let k = screen.readkey_event()?;\nif k.modifiers.contains(\n    KeyModifiers::CONTROL\n) { screen.write(\"Ctrl\")?; }",
        &["readkey", "keypressed"],
    ),
    topic(
        "keypressed delay",
        "Check for a key without waiting or taking it out of the input buffer. delay pauses the current thread for a number of milliseconds.",
        "while !screen.keypressed()? {\n    delay(10);\n}\nlet key = screen.readkey()?;",
        &["readkey", "initcrt"],
    ),
];
