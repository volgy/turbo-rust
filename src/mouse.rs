use crate::{
    App, Mode,
    menu::{Action, MENUS},
};
use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::{Position, Rect},
};
use ratatui_textarea::CursorMove;
use std::io;

#[derive(Clone, Copy, PartialEq)]
pub enum Hit {
    Command(Action),
    Key(KeyCode),
    Item(usize),
    Choice(usize),
    Editor,
    Diagnostic,
    Panel,
}

#[derive(Default)]
pub struct Mouse {
    // Rebuilt by the renderer, so hit testing uses the exact displayed cells.
    regions: Vec<(Rect, Hit)>,
    pressed: Option<Hit>,
}

impl Mouse {
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn register(&mut self, area: Rect, hit: Hit) {
        self.regions.push((area, hit));
    }

    pub fn cancel_drag(&mut self) {
        self.pressed = None;
    }

    pub fn handle(&mut self, app: &mut App, event: MouseEvent) -> io::Result<()> {
        use MouseButton::Left;
        use MouseEventKind::*;
        let point = Position::new(event.column, event.row);
        let hit = self
            .regions
            .iter()
            .rev()
            .find(|(area, _)| area.contains(point))
            .map(|(_, h)| *h);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        match event.kind {
            ScrollUp | ScrollDown => {
                let down = event.kind == ScrollDown;
                match app.mode {
                    Mode::Edit if hit == Some(Hit::Editor) => {
                        app.windows[app.active]
                            .text
                            .scroll((if down { 1 } else { -1 }, 0));
                    }
                    Mode::Edit if hit == Some(Hit::Diagnostic) => {
                        app.jump(if down { 1 } else { -1 })?
                    }
                    Mode::Browse(..) | Mode::Choose(_) | Mode::Info(..) | Mode::Menu(..) => {
                        app.key(key(if down { KeyCode::Down } else { KeyCode::Up }))?;
                    }
                    _ => {}
                }
            }
            Down(Left) => {
                self.pressed = hit;
                match hit {
                    Some(Hit::Command(Action::OpenMenu(i))) => {
                        app.action(Action::OpenMenu(i))?;
                    }
                    Some(Hit::Editor) => {
                        self.place(app, point, event.modifiers.contains(KeyModifiers::SHIFT));
                    }
                    None if !matches!(app.mode, Mode::Edit) => app.key(key(KeyCode::Esc))?,
                    _ => {}
                }
            }
            Drag(Left) if self.pressed == Some(Hit::Editor) => self.place(app, point, true),
            Drag(Left) | Moved => {
                if let Mode::Menu(m, Some(item)) = &mut app.mode {
                    match hit {
                        Some(Hit::Command(Action::OpenMenu(i))) if i != *m => {
                            *m = i;
                            *item = 0;
                        }
                        Some(Hit::Item(i)) => *item = i,
                        _ => {}
                    }
                }
            }
            Up(Left) => {
                let pressed = self.pressed.take();
                if pressed == Some(Hit::Editor) {
                    // A terminal may send a release without intermediate drag events.
                    self.place(app, point, true);
                    return Ok(());
                }
                let menu_drag = matches!(
                    pressed,
                    Some(Hit::Command(Action::OpenMenu(_)) | Hit::Item(_))
                );
                if menu_drag
                    && let Some(Hit::Item(i)) = hit
                    && let Mode::Menu(m, _) = app.mode
                {
                    return app.action(MENUS[m].1[i].0);
                }
                if hit != pressed {
                    return Ok(());
                }
                match hit {
                    Some(Hit::Command(Action::OpenMenu(_))) => {}
                    Some(Hit::Command(a)) => app.action(a)?,
                    Some(Hit::Key(k)) => app.key(key(k))?,
                    Some(Hit::Choice(i)) => {
                        if let Mode::Browse(_, index) | Mode::Choose(index) = &mut app.mode {
                            *index = i;
                            app.key(key(KeyCode::Enter))?;
                        }
                    }
                    Some(Hit::Diagnostic) => app.jump(0)?,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn place(&self, app: &mut App, p: Position, extend: bool) {
        let Some((area, _)) = self.regions.iter().find(|(_, h)| *h == Hit::Editor) else {
            return;
        };
        let text = &mut app.windows[app.active].text;
        let (top, left) = text.scroll_offset();
        let row = p.y.clamp(area.y, area.bottom() - 1) - area.y;
        let col = p.x.clamp(area.x, area.right() - 1) - area.x;
        let pos = text.screen_to_data(top as usize + row as usize, left as usize + col as usize);
        if !extend {
            text.cancel_selection();
        } else if !text.is_selecting() && pos != text.cursor() {
            text.start_selection();
        }
        text.move_cursor(CursorMove::Jump(pos.0 as u16, pos.1 as u16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui;
    use ratatui::{
        Terminal,
        backend::TestBackend,
        crossterm::event::{MouseButton::Left, MouseEventKind::*},
    };
    use std::path::Path;

    fn send(app: &mut App, mouse: &mut Mouse, kind: MouseEventKind, column: u16, row: u16) {
        Terminal::new(TestBackend::new(80, 25))
            .unwrap()
            .draw(|frame| ui::draw(frame, app, mouse))
            .unwrap();
        mouse
            .handle(
                app,
                MouseEvent {
                    kind,
                    column,
                    row,
                    modifiers: KeyModifiers::NONE,
                },
            )
            .unwrap();
    }

    #[test]
    fn drag_selects_screen_cells_after_scrolling() {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut mouse = Mouse::default();
        app.windows[0].text = ratatui_textarea::TextArea::from(std::iter::repeat_n("\t界rust", 50));
        app.windows[0].text.set_tab_length(4);
        send(&mut app, &mut mouse, ScrollDown, 5, 5);
        send(&mut app, &mut mouse, Down(Left), 7, 2);
        send(&mut app, &mut mouse, Drag(Left), 11, 2);
        send(&mut app, &mut mouse, Up(Left), 11, 2);
        assert_eq!(
            app.windows[0].text.selection_range(),
            Some(((1, 2), (1, 6)))
        );
        app.action(Action::Copy).unwrap();
        assert_eq!(app.clipboard, "rust");
        assert!(!app.windows[0].dirty);
    }

    #[test]
    fn drag_through_menu_and_dismiss_without_clicking_through() {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut mouse = Mouse::default();
        send(&mut app, &mut mouse, Down(Left), 5, 0);
        send(&mut app, &mut mouse, Drag(Left), 10, 3);
        send(&mut app, &mut mouse, Up(Left), 10, 3);
        assert!(matches!(app.mode, Mode::Browse(..)));
        for kind in [Down(Left), Up(Left)] {
            send(&mut app, &mut mouse, kind, 3, 1);
        }
        assert!(matches!(app.mode, Mode::Edit));
        assert_eq!(app.windows.len(), 1);
        for kind in [Down(Left), Up(Left)] {
            send(&mut app, &mut mouse, kind, 76, 1);
        }
        assert!(app.zoom);
    }
}
