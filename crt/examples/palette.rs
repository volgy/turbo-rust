// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use crt::*;

fn main() -> std::io::Result<()> {
    let mut screen = initcrt()?;
    let mut selected = YELLOW as usize;

    screen.textbackground(BLUE)?;
    screen.clrscr()?;
    screen.textcolor(WHITE)?;
    screen.gotoxy(4, 2)?;
    screen.write("Turbo Rust  /  Crt palette")?;
    screen.gotoxy(4, 11)?;
    screen.write("Arrows  Select     Esc  Exit")?;

    loop {
        for (i, color) in PALETTE.into_iter().enumerate() {
            screen.gotoxy(4 + (i % 4) as u16 * 7, 4 + (i / 4) as u16)?;
            screen.textbackground(color)?;
            screen.textcolor(if i < 9 { WHITE } else { BLACK })?;
            if i == selected {
                screen.write(format!("> {i:02} < "))?;
            } else {
                screen.write(format!("  {i:02}   "))?;
            }
        }

        screen.textbackground(BLACK)?;
        screen.textcolor(PALETTE[selected])?;
        screen.gotoxy(4, 9)?;
        screen.write("  Turbo Rust  ")?;
        screen.textcolor(WHITE)?;
        let name = format!("{:?}", PALETTE[selected]);
        screen.write(format!("{name:<14}"))?;

        selected = match screen.readkey()? {
            KeyCode::Left => (selected + 15) % 16,
            KeyCode::Right => (selected + 1) % 16,
            KeyCode::Up => (selected + 12) % 16,
            KeyCode::Down => (selected + 4) % 16,
            KeyCode::Esc => break,
            _ => selected,
        };
    }
    Ok(())
}
