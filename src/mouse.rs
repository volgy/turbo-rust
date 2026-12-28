// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{App, Mode, menu::Action};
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
    Editor(usize),
    Scroll(ScrollBar),
    Breakpoint(usize, usize),
    DebugRow(usize),
    Template(usize),
    HelpLink(usize),
    Frame(usize, bool),
    Diagnostic,
    Panel,
}

#[derive(Clone, Copy, PartialEq)]
pub struct ScrollBar {
    pub area: Rect,
    pub page: u16,
    pub max: u16,
    pub thumb: u16,
    offset: u16,
}

impl ScrollBar {
    pub fn new(area: Rect, page: u16, extent: usize, offset: u16) -> Option<Self> {
        let len = area.width.max(area.height);
        if len < 4 || page == u16::MAX || extent <= page as usize {
            return None;
        }
        let max = extent.min(u16::MAX as usize) as u16 - page;
        let thumb = 1 + Self::scale(offset.min(max), max, len - 3);
        Some(Self {
            area,
            page,
            max,
            thumb,
            offset,
        })
    }

    fn scale(value: u16, from: u16, to: u16) -> u16 {
        ((u32::from(value) * u32::from(to) + u32::from(from / 2)) / u32::from(from)) as u16
    }

    fn index(self, point: Position) -> u16 {
        if self.area.width == 1 {
            point.y.saturating_sub(self.area.y)
        } else {
            point.x.saturating_sub(self.area.x)
        }
    }

    fn scroll(self, app: &mut App, point: Position, dragging: bool) {
        let text = &mut app.windows[app.active].text;
        let vertical = self.area.width == 1;
        let (y, x) = text.scroll_offset();
        let offset = i32::from(if vertical { y } else { x });
        let len = self.area.width.max(self.area.height);
        let at = self.index(point);
        let target = if dragging && at == self.thumb {
            i32::from(self.offset)
        } else if dragging {
            let track = at.clamp(1, len - 2) - 1;
            i32::from(Self::scale(track, len - 3, self.max))
        } else if at == 0 {
            offset - 1
        } else if at == len - 1 {
            offset + 1
        } else if at < self.thumb {
            offset - i32::from(self.page)
        } else {
            offset + i32::from(self.page)
        };
        let mut delta = target.clamp(0, i32::from(self.max)) - offset;
        // A thumb drag can span more than one signed 16-bit scroll.
        let limit = i32::from(i16::MAX);
        while delta != 0 {
            let step = delta.clamp(-limit, limit) as i16;
            text.scroll(if vertical { (step, 0) } else { (0, step) });
            delta -= i32::from(step);
        }
    }
}

#[derive(Default)]
pub struct Mouse {
    // Rebuilt by the renderer, so hit testing uses the exact displayed cells.
    regions: Vec<(Rect, Hit)>,
    pressed: Option<Hit>,
    drag: Option<(Position, Rect, bool)>,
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
        self.drag = None;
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
                match (&app.mode, hit) {
                    (Mode::Edit | Mode::DebugPane, Some(Hit::DebugRow(_))) => {
                        app.inspector_key(key(if down { KeyCode::Down } else { KeyCode::Up }))?;
                    }
                    (Mode::Edit | Mode::DebugPane, Some(Hit::Editor(i))) => {
                        app.windows[i].text.scroll((if down { 1 } else { -1 }, 0));
                    }
                    (_, Some(Hit::Scroll(bar))) => {
                        let end = if down {
                            bar.area.bottom() - 1
                        } else {
                            bar.area.y
                        };
                        let x = if down {
                            bar.area.right() - 1
                        } else {
                            bar.area.x
                        };
                        bar.scroll(app, Position::new(x, end), false);
                    }
                    (Mode::Edit, Some(Hit::Diagnostic)) => app.jump(if down { 1 } else { -1 })?,
                    (
                        Mode::Browse(..)
                        | Mode::Local(..)
                        | Mode::Recent(..)
                        | Mode::Locations(..)
                        | Mode::Choose(_)
                        | Mode::Help(_)
                        | Mode::Info(..)
                        | Mode::Menu(..)
                        | Mode::Create(_),
                        _,
                    ) => {
                        app.key(key(if down { KeyCode::Down } else { KeyCode::Up }))?;
                    }
                    _ => {}
                }
            }
            Down(MouseButton::Right) => {
                if let Some(Hit::Editor(i)) = hit
                    && matches!(app.mode, Mode::Edit)
                {
                    self.cancel_drag();
                    app.focus(i);
                    if !app.windows[i].text.is_selecting() {
                        self.place(app, point, false);
                    }
                    app.mode = Mode::Local(Some(point), 0);
                }
            }
            Down(Left) => {
                self.drag = None;
                self.pressed = hit;
                match hit {
                    Some(Hit::Scroll(bar)) => {
                        if bar.index(point) != bar.thumb {
                            bar.scroll(app, point, false);
                            self.pressed = None;
                        }
                    }
                    Some(Hit::Command(Action::OpenMenu(i))) => {
                        app.action(Action::OpenMenu(i))?;
                    }
                    Some(Hit::Frame(i, resize)) => {
                        app.focus(i);
                        self.drag = Some((point, app.window_rect(i), resize));
                    }
                    Some(Hit::Editor(i)) => {
                        app.mode = Mode::Edit;
                        app.focus(i);
                        self.place(app, point, event.modifiers.contains(KeyModifiers::SHIFT));
                    }
                    None if !matches!(app.mode, Mode::Edit | Mode::Compiling(_)) => {
                        app.key(key(KeyCode::Esc))?
                    }
                    _ => {}
                }
            }
            Drag(Left) | Up(Left) if matches!(self.pressed, Some(Hit::Scroll(_))) => {
                if let Some(Hit::Scroll(bar)) = self.pressed {
                    bar.scroll(app, point, true);
                }
                if matches!(event.kind, Up(_)) {
                    self.cancel_drag();
                }
            }
            Drag(Left) | Up(Left) if self.drag.is_some() => {
                let (start, rect, resize) = self.drag.unwrap();
                if point != start || matches!(event.kind, Drag(_)) {
                    let r = crate::desktop::adjust(
                        rect,
                        app.area,
                        resize,
                        i32::from(point.x) - i32::from(start.x),
                        i32::from(point.y) - i32::from(start.y),
                    );
                    app.position(r);
                }
                if matches!(event.kind, Up(_)) {
                    self.cancel_drag();
                }
            }
            Drag(Left) if matches!(self.pressed, Some(Hit::Editor(_))) => {
                self.place(app, point, true)
            }
            Drag(Left) | Moved => {
                if let Mode::Local(_, i) = &mut app.mode
                    && let Some(Hit::Choice(row)) = hit
                {
                    *i = row;
                }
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
                if matches!(pressed, Some(Hit::Editor(_))) {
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
                    && let Some(item) = crate::menu::items(m, &app.closed).get(i)
                {
                    return app.action(item.0);
                }
                if hit != pressed {
                    return Ok(());
                }
                match hit {
                    Some(Hit::Command(Action::OpenMenu(_))) => {}
                    Some(Hit::Command(a)) => app.action(a)?,
                    Some(Hit::Key(k)) => app.key(key(k))?,
                    Some(Hit::DebugRow(i)) => {
                        let inspect = &mut app.debug.inspect;
                        let activate = inspect.pane == crate::debug::inspect::Pane::Stack
                            || (matches!(app.mode, Mode::DebugPane) && inspect.row == i);
                        inspect.row = i;
                        app.mode = Mode::DebugPane;
                        if activate {
                            app.inspector_key(key(KeyCode::Enter))?;
                        }
                    }
                    Some(Hit::Breakpoint(i, line)) => {
                        app.focus(i);
                        app.toggle_breakpoint(i, line)?;
                    }
                    Some(Hit::HelpLink(i)) => {
                        if let Mode::Help(viewer) = &mut app.mode {
                            viewer.follow(i);
                        }
                    }
                    Some(Hit::Template(i)) => {
                        if let Mode::Create(setup) = &mut app.mode {
                            setup.template = i;
                        }
                    }
                    Some(Hit::Choice(i)) => {
                        if let Mode::Browse(_, index, _)
                        | Mode::Local(_, index)
                        | Mode::Recent(_, index)
                        | Mode::Locations(_, _, index)
                        | Mode::Choose(index) = &mut app.mode
                        {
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
        let Some((area, _)) = self
            .regions
            .iter()
            .find(|(_, h)| *h == Hit::Editor(app.active))
        else {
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
    fn scrollbar_arrows_pages_and_drag_use_the_editor_viewport() {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut mouse = Mouse::default();
        let line = format!("\t界{}", "x".repeat(200));
        app.windows[0].text = ratatui_textarea::TextArea::from(std::iter::repeat_n(line, 100));
        app.windows[0].text.set_tab_length(4);
        // The 80x25 desktop leaves 78 columns and 16 lines for text.
        for kind in [Down(Left), Up(Left)] {
            send(&mut app, &mut mouse, kind, 79, 17);
        }
        assert_eq!(app.windows[0].text.scroll_offset(), (1, 0));
        for kind in [Down(Left), Up(Left)] {
            send(&mut app, &mut mouse, kind, 79, 10);
        }
        assert_eq!(app.windows[0].text.scroll_offset(), (17, 0));
        send(&mut app, &mut mouse, Down(Left), 79, 6);
        send(&mut app, &mut mouse, Drag(Left), 73, 24);
        assert_eq!(app.windows[0].text.scroll_offset(), (84, 0));
        send(&mut app, &mut mouse, Up(Left), 79, 6);
        assert_eq!(app.windows[0].text.scroll_offset(), (17, 0));
        send(&mut app, &mut mouse, Down(Left), 16, 18);
        send(&mut app, &mut mouse, Up(Left), 79, 18);
        assert_eq!(app.windows[0].text.scroll_offset(), (17, 129));
        assert!(!app.windows[0].text.is_selecting());
        assert!(!app.windows[0].dirty);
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

    #[test]
    fn drag_inactive_tile_to_resize_then_move_and_raise_it() {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut mouse = Mouse::default();
        app.action(Action::Manifest).unwrap();
        app.action(Action::Tile).unwrap();
        send(&mut app, &mut mouse, Down(Left), 38, 18);
        send(&mut app, &mut mouse, Drag(Left), 33, 14);
        send(&mut app, &mut mouse, Up(Left), 33, 14);
        assert_eq!(app.active, 0);
        assert_eq!(app.window_rect(0), Rect::new(0, 1, 35, 14));
        send(&mut app, &mut mouse, Down(Left), 20, 1);
        send(&mut app, &mut mouse, Up(Left), 34, 3);
        assert_eq!(app.window_rect(0), Rect::new(14, 3, 35, 14));
        for (x, expected) in [(44, 0), (55, 1), (44, 1)] {
            send(&mut app, &mut mouse, Down(Left), x, 5);
            send(&mut app, &mut mouse, Up(Left), x, 5);
            assert_eq!(app.active, expected);
        }
    }

    #[test]
    fn smallest_terminal_keeps_project_controls_clickable_and_zoom_uses_messages_area() {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut mouse = Mouse::default();
        let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
        app.action(Action::NewProject).unwrap();
        terminal
            .draw(|frame| ui::draw(frame, &mut app, &mut mouse))
            .unwrap();
        for key in [KeyCode::Enter, KeyCode::F(3), KeyCode::Esc] {
            assert!(mouse.regions.iter().any(|(_, hit)| *hit == Hit::Key(key)));
        }
        for index in 0..crate::create::TEMPLATES.len() {
            assert!(
                mouse
                    .regions
                    .iter()
                    .any(|(_, hit)| matches!(hit, Hit::Template(i) if *i==index))
            );
        }
        app.action(Action::Zoom).unwrap();
        terminal
            .draw(|frame| ui::draw(frame, &mut app, &mut mouse))
            .unwrap();
        assert!(
            mouse
                .regions
                .contains(&(Rect::new(1, 2, 38, 8), Hit::Editor(0)))
        );
    }

    #[test]
    fn click_help_index_follow_link_and_return_without_editing() {
        use crate::help::Page;
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut mouse = Mouse::default();
        app.action(Action::HelpIndex).unwrap();
        app.paste("circle".into());
        for (x, y) in [(16, 6), (10, 17)] {
            for kind in [Down(Left), Up(Left)] {
                send(&mut app, &mut mouse, kind, x, y);
            }
        }
        assert!(
            matches!(&app.mode, Mode::Help(h) if matches!(h.page, Page::Topic{entry,..} if entry.name == "setcolor"))
        );
        for kind in [Down(Left), Up(Left)] {
            send(&mut app, &mut mouse, kind, 9, 5);
        }
        assert!(matches!(app.mode, Mode::Edit));
        assert_eq!(app.windows[0].text.cursor(), (0, 0));
        assert!(!app.windows[0].dirty);
    }

    #[test]
    fn breakpoint_margin_tracks_scrolling_and_is_saved_with_the_desktop() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(root).unwrap();
        let mut mouse = Mouse::default();
        app.state_dir = Some(tmp.path().to_owned());
        send(&mut app, &mut mouse, ScrollDown, 5, 5);
        for kind in [Down(Left), Up(Left)] {
            send(&mut app, &mut mouse, kind, 0, 4);
        }
        let source = app.windows[0].path.clone();
        assert!(app.debug.points[&source].contains(&4));
        assert!(!app.windows[0].dirty);
        app.save_desktop().unwrap();
        let mut reopened = App::new(root).unwrap();
        reopened.state_dir = app.state_dir;
        reopened.restore_desktop(None);
        assert_eq!(reopened.debug.points, app.debug.points);
    }
}
