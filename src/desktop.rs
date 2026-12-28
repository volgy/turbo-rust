// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use ratatui::layout::Rect;
use ratatui_textarea::CursorMove;
use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::DefaultHasher,
    env, fs,
    hash::{Hash, Hasher},
    io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

use crate::{App, Editor, Mode};

const MIN_WIDTH: u16 = 20;
const MIN_HEIGHT: u16 = 4;

// Keep even a large saved layout usable on a smaller terminal.
fn fit(rect: Rect, area: Rect) -> Rect {
    let w = rect.width.max(MIN_WIDTH).min(area.width);
    let h = rect.height.max(MIN_HEIGHT).min(area.height);
    Rect::new(
        rect.x.clamp(area.x, area.right() - w),
        rect.y.clamp(area.y, area.bottom() - h),
        w,
        h,
    )
}

pub fn adjust(mut r: Rect, area: Rect, resize: bool, dx: i32, dy: i32) -> Rect {
    let shift = |v: u16, d: i32| (v as i32 + d).clamp(0, u16::MAX as i32) as u16;
    if resize {
        r.width = shift(r.width, dx).min(area.right().saturating_sub(r.x));
        r.height = shift(r.height, dy).min(area.bottom().saturating_sub(r.y));
    } else {
        r.x = shift(r.x, dx);
        r.y = shift(r.y, dy);
    }
    fit(r, area)
}

fn cascade(i: usize, count: usize, area: Rect) -> Rect {
    let steps = area
        .height
        .saturating_sub(MIN_HEIGHT)
        .min(count.min(4) as u16);
    let offset = (i % (steps + 1) as usize) as u16;
    fit(
        Rect::new(
            area.x + 2 * offset,
            area.y + offset,
            area.width.saturating_sub(steps * 2),
            area.height - steps,
        ),
        area,
    )
}

impl App {
    pub fn focus(&mut self, i: usize) {
        self.active = i;
        self.windows[i].layer = self.windows.iter().map(|w| w.layer).max().unwrap_or(0) + 1;
    }

    pub fn window_rect(&self, i: usize) -> Rect {
        let area = self.area;
        if self.windows.len() == 1 && self.windows[i].bounds.is_none() {
            return area;
        }
        if self.tiled {
            let n = self.windows.len();
            let max_cols = (area.width / MIN_WIDTH).max(1) as usize;
            let max_rows = (area.height / MIN_HEIGHT).max(1) as usize;
            if n <= max_cols * max_rows {
                let cols = ((n - 1).isqrt() + 1)
                    .max(n.div_ceil(max_rows))
                    .min(max_cols);
                let rows = n.div_ceil(cols);
                let (row, col) = (i / cols, i % cols);
                let count = cols.min(n - row * cols);
                let x = |j: usize| area.x + (j * area.width as usize / count) as u16;
                let y = |j: usize| area.y + (j * area.height as usize / rows) as u16;
                return Rect::new(x(col), y(row), x(col + 1) - x(col), y(row + 1) - y(row));
            }
        }
        self.windows[i]
            .bounds
            .map_or_else(|| cascade(i, self.windows.len(), area), |r| fit(r, area))
    }

    // Freeze the current tiles before moving an individual window.
    pub fn position(&mut self, rect: Rect) {
        if self.tiled {
            for i in 0..self.windows.len() {
                self.windows[i].bounds = Some(self.window_rect(i));
            }
            self.tiled = false;
        }
        self.windows[self.active].bounds = Some(rect);
    }

    pub fn arrange(&mut self, tiled: bool) {
        self.zoom = false;
        self.tiled = tiled;
        for w in &mut self.windows {
            w.bounds = None;
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Session {
    root: PathBuf,
    target: Option<PathBuf>,
    release: bool,
    tiled: bool,
    zoom: bool,
    windows: Vec<Window>,
    #[serde(default)]
    closed: Vec<Closed>,
    #[serde(default)]
    breakpoints: crate::debug::Points,
    #[serde(default)]
    watches: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Closed {
    pub path: PathBuf,
    pub cursor: (u16, u16),
}

#[derive(Serialize, Deserialize)]
struct Window {
    path: PathBuf,
    cursor: (usize, usize),
    bounds: Option<[u16; 4]>,
    layer: usize,
}

pub fn state_dir() -> Option<PathBuf> {
    env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|p| p.join(".local/state")))
        .map(|p| p.join("turbo-rust"))
}

fn file(dir: &Path, root: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    root.hash(&mut h);
    dir.join(format!("{:016x}.json", h.finish()))
}

impl App {
    pub fn recent_projects(&self) -> Vec<PathBuf> {
        let Some(dir) = &self.state_dir else {
            return vec![];
        };
        let Ok(entries) = fs::read_dir(dir) else {
            return vec![];
        };
        let mut files = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != "json" || !entry.file_type().ok()?.is_file() {
                    return None;
                }
                Some((entry.metadata().ok()?.modified().ok()?, path))
            })
            .collect::<Vec<_>>();
        files.sort_unstable_by(|a, b| b.cmp(a));
        files
            .into_iter()
            .filter_map(|(_, path)| {
                let s: Session = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
                (s.root != self.project.root
                    && path == file(dir, &s.root)
                    && s.root.join("Cargo.toml").is_file())
                .then_some(s.root)
            })
            .take(10)
            .collect()
    }

    pub fn save_desktop(&self) -> io::Result<()> {
        let Some(dir) = &self.state_dir else {
            return Ok(());
        };
        let root = &self.project.root;
        let windows = self
            .windows
            .iter()
            .filter(|w| w.path.is_file())
            .map(|w| {
                let pos = w.text.cursor();
                Window {
                    path: w.path.clone(),
                    cursor: (pos.0, pos.1),
                    layer: w.layer,
                    bounds: w.bounds.map(|r| [r.x, r.y, r.width, r.height]),
                }
            })
            .collect();
        let session = Session {
            root: root.clone(),
            target: self.project.target().map(|t| t.source.clone()),
            release: self.project.release,
            tiled: self.tiled,
            zoom: self.zoom,
            windows,
            closed: self.closed.clone(),
            breakpoints: self.debug.points.clone(),
            watches: self
                .debug
                .inspect
                .watches
                .iter()
                .map(|w| w.name.clone())
                .collect(),
        };
        fs::create_dir_all(dir)?;
        let mut temp = NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut temp, &session)?;
        temp.persist(file(dir, root))?;
        Ok(())
    }

    pub fn restore_desktop(&mut self, explicit: Option<&Path>) {
        let Some(dir) = &self.state_dir else { return };
        let Ok(data) = fs::read(file(dir, &self.project.root)) else {
            return;
        };
        let Ok(s) = serde_json::from_slice::<Session>(&data) else {
            return;
        };
        if s.root != self.project.root {
            return;
        }
        let mut windows = Vec::<Editor>::new();
        for state in s.windows {
            let Ok(mut w) = Editor::open(&state.path) else {
                continue;
            };
            if windows.iter().any(|old| old.path == w.path) {
                continue;
            }
            let (row, col) = state.cursor;
            w.text.move_cursor(CursorMove::Jump(
                row.min(65535) as u16,
                col.min(65535) as u16,
            ));
            w.bounds = state.bounds.map(|[x, y, w, h]| Rect::new(x, y, w, h));
            w.layer = state.layer;
            windows.push(w);
        }
        if explicit.is_none()
            && let Some(target) = s.target
            && let Some(i) = self.project.targets.iter().position(|t| t.source == target)
        {
            self.project.selected = Some(i);
        }
        let open = if windows.is_empty() {
            &self.windows
        } else {
            &windows
        };
        self.closed = s
            .closed
            .into_iter()
            .filter(|c| c.path.is_file() && !open.iter().any(|w| w.path == c.path))
            .take(5)
            .collect();
        self.project.release = s.release;
        self.debug.points = s.breakpoints;
        self.debug.inspect.watches = s
            .watches
            .into_iter()
            .map(crate::debug::inspect::Variable::watch)
            .collect();
        if windows.is_empty() {
            return;
        }
        let mut order = (0..windows.len()).collect::<Vec<_>>();
        order.sort_by_key(|&i| windows[i].layer);
        for (layer, &i) in order.iter().enumerate() {
            windows[i].layer = layer;
        }
        self.active = *order.last().unwrap();
        self.windows = windows;
        self.tiled = s.tiled;
        self.zoom = s.zoom;
        self.mode = Mode::Edit;
        if let Some(path) = explicit {
            // An explicit entry point wins over the previous active window.
            if let Err(e) = self.open(path) {
                self.report.status = e.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action::*, Template};
    use ratatui::crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};

    #[test]
    fn file_menu_reopens_closed_files_at_their_previous_cursor() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("demo");
        Template::Console.create(&root)?;
        let mut app = App::new(&root)?;
        app.state_dir = Some(tmp.path().join("state"));
        for i in 0..6 {
            let path = root.join(format!("file{i}.rs"));
            fs::write(&path, "one\ntwo\n")?;
            app.open(&path)?;
            app.windows[app.active]
                .text
                .move_cursor(CursorMove::Jump(1, 1));
            app.action(Close)?;
        }
        assert_eq!(app.closed.len(), 5);
        app.save_desktop()?;
        fs::remove_file(root.join("file4.rs"))?;
        let mut next = App::new(&root)?;
        next.state_dir = app.state_dir;
        next.restore_desktop(None);
        assert_eq!(next.closed.len(), 4);
        for key in [Esc, Char('f'), Char('1')] {
            next.key(KeyEvent::new(key, KeyModifiers::NONE))?;
        }
        let w = &next.windows[next.active];
        assert!(w.path.ends_with("file5.rs"));
        assert_eq!(w.text.cursor(), (1, 1));
        assert_eq!(next.closed.len(), 3);
        Ok(())
    }

    #[test]
    fn desktop_restores_layout_and_target_but_reads_current_files() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("demo");
        let state = tmp.path().join("state");
        Template::Console.create(&root)?;
        fs::create_dir(root.join("examples"))?;
        let example = root.join("examples/demo.rs");
        let removed = root.join("notes.txt");
        fs::write(&example, "fn main() {}")?;
        fs::write(&removed, "notes")?;
        let mut app = App::new(&example)?;
        app.state_dir = Some(state.clone());
        app.action(Manifest)?;
        app.open(&removed)?;
        app.action(Window(0))?;
        app.action(Release)?;
        let bounds = Rect::new(22, 6, 52, 12);
        app.position(bounds);
        app.windows[0].text.move_cursor(CursorMove::Jump(0, 4));
        app.save_desktop()?;

        fs::remove_file(removed)?;
        fs::write(&example, "// new version")?;
        let mut reopened = App::new(&root)?;
        reopened.state_dir = Some(state.clone());
        reopened.restore_desktop(None);
        assert_eq!(reopened.windows.len(), 2);
        assert_eq!(reopened.active, 0);
        assert_eq!(reopened.windows[0].text.lines()[0], "// new version");
        assert_eq!(reopened.windows[0].text.cursor(), (0, 4));
        assert_eq!(reopened.project.target().unwrap().flag, "--example");
        assert!(reopened.project.release);
        assert_eq!(reopened.window_rect(0), bounds);
        reopened.area = Rect::new(0, 1, 40, 5);
        assert_eq!(reopened.window_rect(0), reopened.area);
        let main = root.join("src/main.rs");
        let mut explicit = App::new(&main)?;
        explicit.state_dir = Some(state.clone());
        explicit.restore_desktop(Some(&main));
        assert_eq!(explicit.project.target().unwrap().flag, "--bin");
        assert_eq!(explicit.windows[explicit.active].path, main.canonicalize()?);

        fs::write(file(&state, &reopened.project.root), b"{broken")?;
        let mut fresh = App::new(&root)?;
        fresh.state_dir = Some(state);
        fresh.restore_desktop(None);
        assert_eq!(fresh.windows.len(), 1);
        assert!(!fresh.project.release);
        Ok(())
    }

    #[test]
    fn keyboard_move_can_cancel_or_accept_without_losing_other_tiles() -> io::Result<()> {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR")))?;
        app.action(Manifest)?;
        app.action(Tile)?;
        let left = app.window_rect(0);
        let right = app.window_rect(1);
        assert_eq!(left.right(), right.x);
        app.action(Zoom)?;
        app.action(MoveSize)?;
        app.key(KeyEvent::new(Left, KeyModifiers::SHIFT))?;
        app.key(KeyEvent::new(Esc, KeyModifiers::NONE))?;
        assert!(app.zoom && app.tiled);
        app.action(MoveSize)?;
        app.key(KeyEvent::new(Left, KeyModifiers::SHIFT))?;
        app.key(KeyEvent::new(Right, KeyModifiers::NONE))?;
        app.key(KeyEvent::new(Enter, KeyModifiers::NONE))?;
        assert!(!app.zoom && !app.tiled);
        assert_eq!(app.window_rect(0), left);
        assert_eq!(app.window_rect(1).width, right.width - 1);
        assert_eq!(app.window_rect(1).x, right.x + 1);
        Ok(())
    }

    #[test]
    fn project_switch_protects_dirty_buffers_and_reopens_recent_desktop() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let first = tmp.path().join("first");
        let second = tmp.path().join("second");
        Template::Console.create(&first)?;
        let mut app = App::new(&first)?;
        app.state_dir = Some(tmp.path().join("state"));
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.paste("// hello\n".into());
        app.request_switch(second.clone(), Some(Template::Library))?;
        app.key(key(Esc))?;
        assert!(app.windows[0].dirty && !second.exists());
        app.request_switch(first.clone(), Some(Template::Library))?;
        assert!(app.key(key(Char('n'))).is_err());
        assert!(app.windows[0].dirty);
        app.action(Manifest)?;
        app.action(Tile)?;
        app.request_switch(second.clone(), Some(Template::Library))?;
        app.key(key(Char('y')))?;
        assert_eq!(app.project.root, second.canonicalize()?);
        assert!(fs::read_to_string(first.join("src/main.rs"))?.starts_with("// hello"));
        app.action(RecentProjects)?;
        assert!(matches!(app.mode, Mode::Recent(_, 0)));
        app.key(key(Enter))?;
        assert_eq!(app.project.root, first.canonicalize()?);
        assert_eq!(app.windows.len(), 2);
        assert!(app.tiled);
        Ok(())
    }
}
