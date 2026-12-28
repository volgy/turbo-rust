// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use crt::*;

fn main() -> std::io::Result<()> {
    let mut screen = initcrt()?;
    screen.textbackground(BLUE)?;
    screen.clrscr()?;
    screen.textcolor(WHITE)?;
    screen.cputs("Turbo Rust  /  Rainbow typewriter\r\n")?;
    screen.cputs("Type to draw   Enter starts a line   Esc exits\r\n\r\n")?;
    let mut colors = [LIGHTCYAN, LIGHTGREEN, YELLOW, LIGHTRED, LIGHTMAGENTA]
        .into_iter()
        .cycle();
    loop {
        screen.textcolor(colors.next().unwrap())?;
        match screen.getche()? {
            KeyCode::Esc => break,
            KeyCode::Tab => screen.cputs("    ")?,
            _ => {}
        }
    }
    Ok(())
}
