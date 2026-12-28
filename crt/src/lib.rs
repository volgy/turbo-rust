// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! A small subset of Turbo Pascal's Crt unit for interactive terminals.
//!
//! ```no_run
//! use crt::*;
//!
//! fn main() -> std::io::Result<()> {
//!     let mut screen = initcrt()?;
//!     screen.textbackground(BLUE)?;
//!     screen.clrscr()?;
//!     screen.textcolor(YELLOW)?;
//!     screen.gotoxy(3, 2)?;
//!     screen.write("Press Esc to return")?;
//!     while screen.readkey()? != KeyCode::Esc {}
//!     Ok(())
//! }
//! ```
//! Use one screen at a time. Dropping it returns to the previous screen.
//! Terminal settings determine the actual shades of the sixteen colors.

pub use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyEventKind},
    execute,
    style::{Color as Ansi, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, IsTerminal, Stdout},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    BLACK,
    BLUE,
    GREEN,
    CYAN,
    RED,
    MAGENTA,
    BROWN,
    LIGHTGRAY,
    DARKGRAY,
    LIGHTBLUE,
    LIGHTGREEN,
    LIGHTCYAN,
    LIGHTRED,
    LIGHTMAGENTA,
    YELLOW,
    WHITE,
}
pub use Color::*;
pub const PALETTE: [Color; 16] = [
    BLACK,
    BLUE,
    GREEN,
    CYAN,
    RED,
    MAGENTA,
    BROWN,
    LIGHTGRAY,
    DARKGRAY,
    LIGHTBLUE,
    LIGHTGREEN,
    LIGHTCYAN,
    LIGHTRED,
    LIGHTMAGENTA,
    YELLOW,
    WHITE,
];

impl Color {
    fn ansi(self) -> Ansi {
        // DOS puts blue first. ANSI puts red first.
        use Ansi::*;
        [
            Black,
            DarkBlue,
            DarkGreen,
            DarkCyan,
            DarkRed,
            DarkMagenta,
            DarkYellow,
            Grey,
            DarkGrey,
            Blue,
            Green,
            Cyan,
            Red,
            Magenta,
            Yellow,
            White,
        ][self as usize]
    }
}

/// Owns the terminal until the screen goes out of scope.
pub struct Crt {
    _guard: MutexGuard<'static, ()>,
    out: Stdout,
    restore_raw: bool,
    foreground: Color,
    pending: Option<KeyEvent>,
}

/// Switch to a blank alternate screen and enable immediate key input.
pub fn initcrt() -> io::Result<Crt> {
    static ACTIVE: Mutex<()> = Mutex::new(());
    let guard = match ACTIVE.try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(_) => return Err(io::Error::other("Crt is already active")),
    };
    let out = io::stdout();
    if !out.is_terminal() || !io::stdin().is_terminal() {
        return Err(io::Error::other("Crt requires an interactive terminal"));
    }
    let restore_raw = !terminal::is_raw_mode_enabled()?;
    if restore_raw {
        terminal::enable_raw_mode()?;
    }
    let mut screen = Crt {
        _guard: guard,
        out,
        restore_raw,
        foreground: LIGHTGRAY,
        pending: None,
    };
    execute!(screen.out, EnterAlternateScreen, Hide, ResetColor)?;
    screen.normvideo()?;
    screen.clrscr()?;
    Ok(screen)
}

impl Drop for Crt {
    fn drop(&mut self) {
        let _ = execute!(self.out, ResetColor, LeaveAlternateScreen, Show);
        if self.restore_raw {
            let _ = terminal::disable_raw_mode();
        }
    }
}

fn position(x: u16, y: u16, (width, height): (u16, u16)) -> io::Result<MoveTo> {
    if !(1..=width).contains(&x) || !(1..=height).contains(&y) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Position outside screen",
        ));
    }
    Ok(MoveTo(x - 1, y - 1))
}

impl Crt {
    /// Current screen width and height in terminal cells.
    pub fn size(&self) -> io::Result<(u16, u16)> {
        terminal::size()
    }

    /// Move to column x, row y. The top left cell is (1, 1).
    pub fn gotoxy(&mut self, x: u16, y: u16) -> io::Result<()> {
        let pos = position(x, y, self.size()?)?;
        execute!(self.out, pos)
    }

    /// Write directly at the cursor. Use gotoxy for placement in raw mode.
    pub fn write(&mut self, text: impl std::fmt::Display) -> io::Result<()> {
        execute!(self.out, Print(text))
    }

    /// Clear with the current background and move to (1, 1).
    pub fn clrscr(&mut self) -> io::Result<()> {
        execute!(self.out, Clear(ClearType::All), MoveTo(0, 0))
    }

    /// Erase from the current cell through the end of the row.
    pub fn clreol(&mut self) -> io::Result<()> {
        execute!(self.out, Clear(ClearType::UntilNewLine))
    }

    pub fn textcolor(&mut self, color: Color) -> io::Result<()> {
        execute!(self.out, SetForegroundColor(color.ansi()))?;
        self.foreground = color;
        Ok(())
    }

    pub fn textbackground(&mut self, color: Color) -> io::Result<()> {
        execute!(self.out, SetBackgroundColor(color.ansi()))
    }

    /// Reset to light gray on black.
    pub fn normvideo(&mut self) -> io::Result<()> {
        self.textcolor(LIGHTGRAY)?;
        self.textbackground(BLACK)
    }

    /// Select the bright version of the current foreground color.
    pub fn highvideo(&mut self) -> io::Result<()> {
        self.textcolor(PALETTE[self.foreground as usize | 8])
    }

    /// Select the dim version of the current foreground color.
    pub fn lowvideo(&mut self) -> io::Result<()> {
        self.textcolor(PALETTE[self.foreground as usize & 7])
    }

    /// Test for input without consuming the next key.
    pub fn keypressed(&mut self) -> io::Result<bool> {
        while self.pending.is_none() && event::poll(Duration::ZERO)? {
            self.pending = key(event::read()?);
        }
        Ok(self.pending.is_some())
    }

    /// Wait for a keystroke, including modifiers. Raw mode delivers Ctrl+C as input.
    pub fn readkey_event(&mut self) -> io::Result<KeyEvent> {
        if let Some(key) = self.pending.take() {
            return Ok(key);
        }
        loop {
            if let Some(key) = key(event::read()?) {
                return Ok(key);
            }
        }
    }

    /// Wait for a key. Arrow and function keys each return a single code.
    pub fn readkey(&mut self) -> io::Result<KeyCode> {
        Ok(self.readkey_event()?.code)
    }
}

fn key(event: Event) -> Option<KeyEvent> {
    match event {
        Event::Key(k) if k.kind != KeyEventKind::Release => Some(k),
        _ => None,
    }
}

/// Pause the calling thread for the given number of milliseconds.
pub fn delay(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_based_coordinates() {
        let pos = |x, y| position(x, y, (80, 25));
        assert_eq!(pos(1, 1).unwrap(), MoveTo(0, 0));
        assert_eq!(pos(80, 25).unwrap(), MoveTo(79, 24));
        for (x, y) in [(0, 1), (1, 0), (81, 1), (1, 26)] {
            assert_eq!(pos(x, y).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
    }

    #[test]
    fn key_down_and_repeat_only() {
        let mut left = KeyEvent::new(KeyCode::Left, KeyModifiers::SHIFT);
        assert_eq!(key(Event::Key(left)), Some(left));
        left.kind = KeyEventKind::Repeat;
        assert_eq!(key(Event::Key(left)), Some(left));
        left.kind = KeyEventKind::Release;
        assert_eq!(key(Event::Key(left)), None);
        assert_eq!(key(Event::Resize(80, 25)), None);
    }

    #[test]
    fn dos_palette_order() {
        for (i, c) in PALETTE.into_iter().enumerate() {
            assert_eq!(c as usize, i);
            assert!(PALETTE[..i].iter().all(|other| other.ansi() != c.ansi()));
        }
        assert_eq!(BLUE.ansi(), Ansi::DarkBlue);
        assert_eq!(LIGHTRED.ansi(), Ansi::Red);
    }
}
