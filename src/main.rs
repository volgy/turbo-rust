// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

mod create;
mod debug;
mod desktop;
mod editor;
mod help;
mod menu;
mod mouse;
mod navigation;
mod project;
mod stdio;
mod syntax;
mod ui;

use create::{Setup, TEMPLATES, Template};
use editor::Editor;
use menu::{
    Action::{self, *},
    MENUS, mnemonic,
};
use project::{Project, Report};
use ratatui::layout::Rect;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        event::{
            self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste,
            EnableMouseCapture, Event, KeyCode::*, KeyEvent, KeyEventKind, KeyModifiers,
            MouseEventKind,
        },
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
};
use ratatui_textarea::CursorMove;
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

enum Browser {
    File,
    Project,
    Folder(Setup),
}

enum Mode {
    Edit,
    Menu(usize, Option<usize>),
    Local(Option<ratatui::layout::Position>, usize),
    About,
    Browse(Vec<PathBuf>, usize, Browser),
    Recent(Vec<PathBuf>, usize),
    Lookup(Action, std::time::Instant),
    Locations(&'static str, Vec<navigation::Location>, usize),
    Create(Setup),
    Compiling(Action),
    Compiled(Action, project::Progress, Duration),
    Switch(PathBuf, Option<Template>),
    Position(Rect, bool),
    Choose(usize),
    Prompt(Action, String),
    Confirm(Action),
    Info(String, String, u16),
    Help(help::Help),
    Inspect(Option<KeyEvent>),
    Screen,
    DebugPane,
}

struct App {
    project: Project,
    windows: Vec<Editor>,
    closed: Vec<desktop::Closed>,
    active: usize,
    mode: Mode,
    analyzer: Option<navigation::Server>,
    history: Vec<navigation::Location>,
    clipboard: String,
    report: Report,
    debug: debug::Debugger,
    zoom: bool,
    tiled: bool,
    area: Rect,
    state_dir: Option<PathBuf>,
    job: Option<project::Build>,
    console: Option<Command>,
    quit: bool,
}

impl App {
    fn new(start: &Path) -> io::Result<Self> {
        let start = start.canonicalize()?;
        let mut notice = String::new();
        let project = Project::load(&start).unwrap_or_else(|e| {
            notice = e.to_string();
            let dir = if start.is_dir() {
                start.as_path()
            } else {
                start.parent().unwrap()
            };
            let root = dir
                .ancestors()
                .find(|p| p.join("Cargo.toml").is_file())
                .unwrap_or(dir);
            Project {
                root: root.to_owned(),
                targets: vec![],
                selected: None,
                release: false,
            }
        });
        let mut app = App {
            project,
            windows: vec![],
            closed: vec![],
            active: 0,
            mode: Mode::Edit,
            analyzer: None,
            history: vec![],
            clipboard: String::new(),
            report: Report::default(),
            debug: debug::Debugger::default(),
            zoom: false,
            tiled: false,
            area: Rect::new(0, 1, 80, 18),
            state_dir: None,
            job: None,
            console: None,
            quit: false,
        };
        if start.is_file() {
            app.open(&start)?;
        } else if let Some(t) = app.project.target() {
            app.open(&t.source.clone())?;
        } else if app.project.targets.is_empty() {
            if !app.project.root.join("Cargo.toml").exists() {
                notice = "No project  •  File > New project".into();
            }
        } else {
            app.mode = Mode::Choose(0);
        }
        app.report.status = if notice.is_empty() {
            "Ready".into()
        } else {
            notice
        };
        Ok(app)
    }

    fn open(&mut self, path: &Path) -> io::Result<()> {
        let path = path.canonicalize()?;
        if let Some(i) = self.windows.iter().position(|w| w.path == path) {
            self.focus(i);
        } else {
            self.windows.push(Editor::open(&path)?);
            self.focus(self.windows.len() - 1);
        }
        self.closed
            .retain(|c| c.path != self.windows[self.active].path);
        Ok(())
    }

    fn browse(&mut self, dir: &Path, purpose: Browser) -> io::Result<()> {
        let mut paths = fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                !matches!(
                    p.file_name().and_then(|s| s.to_str()),
                    Some(".git" | "target")
                )
            })
            .collect::<Vec<_>>();
        match &purpose {
            Browser::File => {}
            Browser::Project => paths.retain(|p| p.is_dir() || p.ends_with("Cargo.toml")),
            Browser::Folder(_) => paths.retain(|p| p.is_dir()),
        }
        paths.sort_by_cached_key(|p| (!p.is_dir(), p.clone()));
        paths.insert(0, dir.join(".."));
        if matches!(purpose, Browser::Folder(_)) {
            paths.insert(0, dir.to_owned());
        }
        self.mode = Mode::Browse(paths, 0, purpose);
        Ok(())
    }

    fn request_switch(&mut self, path: PathBuf, template: Option<Template>) -> io::Result<()> {
        if self.windows.iter().any(|w| w.dirty) {
            self.mode = Mode::Switch(path, template);
            return Ok(());
        }
        self.switch(path, template)
    }

    fn switch(&mut self, path: PathBuf, template: Option<Template>) -> io::Result<()> {
        if let Some(t) = template {
            t.create(&path)?;
        }
        let mut next = Self::new(&path)?;
        if next.project.targets.is_empty() {
            return Err(io::Error::other(next.report.status));
        }
        let saved = self.save_desktop();
        next.state_dir = self.state_dir.clone();
        next.restore_desktop(None);
        if let Err(e) = saved {
            next.report.status = format!("Could not save previous desktop: {e}");
        }
        next.clipboard = std::mem::take(&mut self.clipboard);
        *self = next;
        Ok(())
    }

    fn save_all(&mut self) -> io::Result<()> {
        for w in &mut self.windows {
            w.save()?;
        }
        Ok(())
    }

    fn close(&mut self, action: Action) {
        if action == Quit {
            self.quit = true;
        } else if !self.windows.is_empty() {
            let editor = self.windows.remove(self.active);
            if editor.path.is_file() {
                let pos = editor.text.cursor();
                let coord = |n| u16::try_from(n).unwrap_or(u16::MAX);
                self.closed.retain(|c| c.path != editor.path);
                self.closed.insert(
                    0,
                    desktop::Closed {
                        path: editor.path,
                        cursor: (coord(pos.0), coord(pos.1)),
                    },
                );
                self.closed.truncate(5);
            }
            self.active = self
                .windows
                .iter()
                .enumerate()
                .max_by_key(|(_, w)| w.layer)
                .map_or(0, |(i, _)| i);
            if self.windows.is_empty() {
                self.zoom = false;
            }
        }
    }

    fn jump(&mut self, step: isize) -> io::Result<()> {
        let n = self.report.issues.len();
        if n == 0 {
            return Ok(());
        }
        self.report.index = (self.report.index as isize + step).rem_euclid(n as isize) as usize;
        let issue = &self.report.issues[self.report.index];
        let coord = |n: usize| u16::try_from(n.saturating_sub(1)).unwrap_or(u16::MAX);
        let pos = CursorMove::Jump(coord(issue.line), coord(issue.column));
        self.open(&issue.path.clone())?;
        let text = &mut self.windows[self.active].text;
        text.cancel_selection();
        text.move_cursor(pos);
        self.zoom = false;
        Ok(())
    }

    fn action(&mut self, action: Action) -> io::Result<()> {
        self.mode = Mode::Edit;
        if self.debug.active() {
            match action {
                Run => return self.debug_action(DebugRun),
                Make | Check | Test | Release | Targets | NewProject | OpenProject
                | RecentProjects | New | Cut | Paste | Undo | Redo | UserScreen => {
                    return Err(io::Error::other(
                        "Reset the debugger first (Ctrl+F2 or Esc D E)",
                    ));
                }
                _ => {}
            }
        }
        let current = self.windows.get_mut(self.active);
        match action {
            Reopen(i) => {
                let Some(file) = self.closed.get(i).cloned() else {
                    return Ok(());
                };
                self.open(&file.path)?;
                self.windows[self.active]
                    .text
                    .move_cursor(CursorMove::Jump(file.cursor.0, file.cursor.1));
            }
            LocalMenu if current.is_some() => self.mode = Mode::Local(None, 0),
            About => self.mode = Mode::About,
            OpenAtCursor if current.is_some() => {
                let path = current.unwrap().file_at_cursor()?;
                self.open(&path)?;
            }
            GoLine if current.is_some() => self.mode = Mode::Prompt(GoLine, String::new()),
            Definition | References => self.lookup(action)?,
            Back => {
                let Some(last) = self.history.pop() else {
                    return Err(io::Error::other("No previous location"));
                };
                self.visit(&last, false)?;
            }
            Breakpoint => {
                if let Some(w) = current {
                    let line = w.text.cursor().0 + 1;
                    self.toggle_breakpoint(self.active, line)?;
                }
            }
            Locals | Watches | CallStack => self.inspect_pane(action),
            AddWatch => self.mode = Mode::Prompt(AddWatch, String::new()),
            DebugLog => self.mode = Mode::Info("Debug output".into(), self.debug.output.clone(), 0),
            DebugRun | StepInto | StepOver | StepOut | RunTo | Reset => {
                return self.debug_action(action);
            }
            Help => self.mode = Mode::Help(help::Help::open(current.as_deref())),
            HelpIndex => self.mode = Mode::Help(help::Help::open(None)),
            Keys => self.mode = Mode::Info("Turbo Rust  •  Keys".into(), ui::HELP.into(), 0),
            License => {
                self.mode = Mode::Info(
                    "Turbo Rust  •  License".into(),
                    concat!(
                        "Copyright (C) 2026 Peter Volgyesi and contributors\n\n",
                        "You may redistribute and modify Turbo Rust, BGI and Crt under the GNU ",
                        "General Public License, version 3 only. They come without warranty.\n\n",
                        include_str!("../LICENSE")
                    )
                    .into(),
                    0,
                )
            }
            InspectKey => self.mode = Mode::Inspect(None),
            OpenMenu(i) => self.mode = Mode::Menu(i, Some(0)),
            Window(i) => {
                if i < self.windows.len() {
                    self.focus(i);
                }
            }
            Log => self.mode = Mode::Info("Messages".into(), self.report.log.clone(), 0),
            UserScreen => self.mode = Mode::Screen,
            Zoom if current.is_some() => self.zoom = !self.zoom,
            Tile | Cascade => self.arrange(action == Tile),
            MoveSize if current.is_some() => {
                self.mode = Mode::Position(self.window_rect(self.active), self.zoom);
                self.zoom = false;
            }
            NewProject | OpenProject | RecentProjects if self.job.is_some() => {
                return Err(io::Error::other("Wait for Cargo before switching projects"));
            }
            NewProject => {
                self.mode = Mode::Create(Setup {
                    directory: self.project.root.clone(),
                    name: String::new(),
                    template: 0,
                    error: None,
                })
            }
            RecentProjects => {
                let roots = self.recent_projects();
                self.mode = if roots.is_empty() {
                    Mode::Info(
                        "Recent projects".into(),
                        "No other saved projects yet.".into(),
                        0,
                    )
                } else {
                    Mode::Recent(roots, 0)
                };
            }
            OpenProject => self.browse(&self.project.root.clone(), Browser::Project)?,
            Next if current.is_some() => self.focus((self.active + 1) % self.windows.len()),
            New | Find => self.mode = Mode::Prompt(action, String::new()),
            Open => self.browse(&self.project.root.clone(), Browser::File)?,
            Manifest => self.open(&self.project.root.join("Cargo.toml"))?,
            Targets | Release if self.job.is_some() => {
                return Err(io::Error::other(
                    "Wait for Cargo before changing targets or profiles",
                ));
            }
            Release => {
                self.project.release = !self.project.release;
                self.report = Report::default();
            }
            Targets => {
                let mut p = Project::load(&self.project.root)?;
                if p.targets.is_empty() {
                    return Err(io::Error::other("No supported Cargo targets"));
                }
                let idx = self
                    .project
                    .target()
                    .and_then(|old| p.targets.iter().position(|t| t.source == old.source));
                p.selected = idx;
                p.release = self.project.release;
                self.project = p;
                self.mode = Mode::Choose(idx.unwrap_or(0));
            }
            Quit | Close => {
                if action == Quit && self.job.is_some() {
                    return Err(io::Error::other("Cargo is still running"));
                }
                let dirty = if action == Quit {
                    self.windows.iter().any(|w| w.dirty)
                } else {
                    current.is_some_and(|w| w.dirty)
                };
                if dirty {
                    self.mode = Mode::Confirm(action);
                } else {
                    self.close(action);
                }
            }
            Check | Make | Run | Test => {
                if self.job.is_some() {
                    return Err(io::Error::other("Cargo is still running"));
                }
                let verb = match action {
                    Check => "check",
                    Make => "build",
                    Run => "run",
                    _ => "test",
                };
                let cmd = self.project.command(verb)?;
                self.save_all()?;
                if matches!(action, Run | Test) {
                    self.console = Some(cmd);
                } else {
                    self.zoom = false;
                    self.report = Report {
                        status: format!("cargo {verb} ..."),
                        ..Report::default()
                    };
                    self.job = Some(project::Build::start(cmd)?);
                    self.mode = Mode::Compiling(action);
                }
            }
            _ => {
                let Some(w) = current else { return Ok(()) };
                match action {
                    Save => w.save()?,
                    Undo => w.edit(|text| text.undo()),
                    Redo => w.edit(|text| text.redo()),
                    Cut | Copy if w.text.is_selecting() => {
                        if action == Cut {
                            w.edit(|text| text.cut());
                        } else {
                            w.text.copy();
                        }
                        self.clipboard = w.text.yank_text();
                    }
                    Paste if !self.clipboard.is_empty() => {
                        w.edit(|text| text.insert_str(&self.clipboard))
                    }
                    MatchBracket => w.match_bracket()?,
                    Again => {
                        w.text.search_forward(false);
                    }
                    PrevError => self.jump(-1)?,
                    NextError => self.jump(1)?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn submit(&mut self, action: Action, s: String) -> io::Result<()> {
        if s.is_empty() {
            return Ok(());
        }
        if matches!(action, AddWatch | EditWatch) {
            return self.submit_watch(s, action == EditWatch);
        }
        if action == GoLine {
            if let Some(w) = self.windows.get_mut(self.active) {
                let max = w.text.lines().len().min(u16::MAX as usize + 1);
                let line = s
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=max).contains(n))
                    .ok_or_else(|| io::Error::other(format!("Enter a line from 1 to {max}")))?;
                w.text.cancel_selection();
                w.text.move_cursor(CursorMove::Jump((line - 1) as u16, 0));
            }
        } else if action == New {
            let path = self.project.root.join(s);
            let name = path
                .file_name()
                .ok_or_else(|| io::Error::other("Enter a file name"))?;
            let path = path.parent().unwrap().canonicalize()?.join(name);
            if path.try_exists()? || self.windows.iter().any(|w| w.path == path) {
                return Err(io::Error::other("File already exists. Use Open."));
            }
            self.windows.push(Editor::new(path, None));
            self.focus(self.windows.len() - 1);
        } else if let Some(w) = self.windows.get_mut(self.active) {
            w.text
                .set_search_pattern(regex::escape(&s))
                .map_err(io::Error::other)?;
            if !w.text.search_forward(true) {
                return Err(io::Error::other("Text not found"));
            }
        }
        Ok(())
    }

    fn key(&mut self, key: KeyEvent) -> io::Result<()> {
        // The macOS window also sends Ctrl+Q. Honor it inside dialogs without
        // inserting a 'q' into a prompt. The key inspector must remain passive.
        if key.code == Char('q')
            && key.modifiers == KeyModifiers::CONTROL
            && !matches!(self.mode, Mode::Inspect(_))
        {
            return self.action(Quit);
        }
        let letter = match key.code {
            Char(c) => c.to_ascii_lowercase(),
            _ => '\0',
        };
        let mode = std::mem::replace(&mut self.mode, Mode::Edit);
        if matches!(mode, Mode::Edit | Mode::Menu(..))
            && let Some(action) = menu::shortcut(key, matches!(mode, Mode::Menu(_, None)))
        {
            return self.action(action);
        }
        match mode {
            Mode::Edit => {
                if matches!(key.code, F(10) | Esc) {
                    self.mode = Mode::Menu(0, None);
                } else if key.modifiers.intersects(
                    KeyModifiers::ALT
                        | KeyModifiers::SUPER
                        | KeyModifiers::META
                        | KeyModifiers::HYPER,
                ) {
                    // Never insert an unhandled shortcut as source text.
                    return Ok(());
                } else if let Some(w) = self.windows.get_mut(self.active) {
                    if key.code == Char('a') && key.modifiers == KeyModifiers::CONTROL {
                        w.text.select_all();
                    } else if self.debug.active()
                        && !matches!(
                            key.code,
                            Up | Down | Left | Right | Home | End | PageUp | PageDown
                        )
                    {
                        return Err(io::Error::other(
                            "Read-only while debugging. Ctrl+F2 or Esc D E to edit.",
                        ));
                    } else if key.code == Enter && !w.text.is_selecting() {
                        w.newline();
                    } else {
                        w.edit(|text| text.input(key));
                    }
                }
            }
            Mode::DebugPane => return self.inspector_key(key),
            Mode::Screen => {}
            Mode::Help(mut viewer) => {
                if viewer.key(key) {
                    self.mode = Mode::Help(viewer);
                }
            }
            Mode::Inspect(_) => {
                if key.code != Esc {
                    self.mode = Mode::Inspect(Some(key));
                }
            }
            Mode::About => {}
            Mode::Local(at, i) => {
                let n = menu::LOCAL.len();
                let selected = match key.code {
                    Esc | F(10) => return Ok(()),
                    Enter => return self.action(menu::LOCAL[i].0),
                    Up => (i + n - 1) % n,
                    Down => (i + 1) % n,
                    _ => {
                        if let Some((action, _)) = menu::LOCAL
                            .iter()
                            .find(|(_, label)| mnemonic(label) == letter)
                        {
                            return self.action(*action);
                        }
                        navigate(key, i, n)
                    }
                };
                self.mode = Mode::Local(at, selected);
            }
            Mode::Menu(m, item) => {
                let items = menu::items(m, &self.closed);
                let item = item.map(|i| i.min(items.len() - 1));
                let n = MENUS.len();
                self.mode = match key.code {
                    Esc | F(10) => Mode::Edit,
                    Left => Mode::Menu((m + n - 1) % n, item.map(|_| 0)),
                    Right => Mode::Menu((m + 1) % n, item.map(|_| 0)),
                    Down => Mode::Menu(m, Some(item.map_or(0, |i| (i + 1) % items.len()))),
                    Up => Mode::Menu(m, Some((item.unwrap_or(0) + items.len() - 1) % items.len())),
                    Enter if item.is_none() => Mode::Menu(m, Some(0)),
                    Enter => return self.action(items[item.unwrap()].0),
                    _ if item.is_none() => Mode::Menu(m, None),
                    _ => {
                        if let Some(i) = items.iter().find(|i| mnemonic(&i.1) == letter) {
                            return self.action(i.0);
                        } else {
                            Mode::Menu(m, item)
                        }
                    }
                };
            }
            Mode::Choose(i) => match key.code {
                Esc => {}
                Enter => {
                    self.open(&self.project.targets[i].source.clone())?;
                    self.project.selected = Some(i);
                    self.report = Report::default();
                }
                _ => self.mode = Mode::Choose(navigate(key, i, self.project.targets.len())),
            },
            Mode::Position(rect, was_zoomed) => match key.code {
                Esc => self.zoom = was_zoomed,
                Enter => self.position(rect),
                code => {
                    let (dx, dy) = match code {
                        Left => (-1, 0),
                        Right => (1, 0),
                        Up => (0, -1),
                        Down => (0, 1),
                        _ => (0, 0),
                    };
                    self.mode = Mode::Position(
                        desktop::adjust(
                            rect,
                            self.area,
                            key.modifiers.contains(KeyModifiers::SHIFT),
                            dx,
                            dy,
                        ),
                        was_zoomed,
                    );
                }
            },
            Mode::Compiling(action) => {
                if key.code == Esc
                    && let Some(job) = &self.job
                {
                    job.cancel()?;
                }
                self.mode = Mode::Compiling(action);
            }
            Mode::Compiled(..) => {}
            Mode::Create(mut setup) => match key.code {
                Esc => {}
                F(3) => self.browse(&setup.directory.clone(), Browser::Folder(setup))?,
                Enter => {
                    let result = setup.destination().and_then(|path| {
                        self.request_switch(path, Some(TEMPLATES[setup.template]))
                    });
                    if let Err(e) = result {
                        setup.error = Some(
                            e.to_string()
                                .lines()
                                .next()
                                .unwrap_or("Cannot create project")
                                .into(),
                        );
                        self.mode = Mode::Create(setup);
                    }
                }
                _ => {
                    setup.error = None;
                    match key.code {
                        Up | BackTab => {
                            setup.template =
                                (setup.template + TEMPLATES.len() - 1) % TEMPLATES.len()
                        }
                        Down | Tab => setup.template = (setup.template + 1) % TEMPLATES.len(),
                        Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                            setup.name.push(c)
                        }
                        Backspace => {
                            setup.name.pop();
                        }
                        _ => {}
                    }
                    self.mode = Mode::Create(setup);
                }
            },
            Mode::Lookup(action, start) => {
                if key.code == Esc {
                    self.analyzer = None;
                } else {
                    self.mode = Mode::Lookup(action, start);
                }
            }
            Mode::Locations(title, locations, i) => match key.code {
                Esc => {}
                Enter => self.visit(&locations[i], true)?,
                _ => {
                    let next = navigate(key, i, locations.len());
                    self.mode = Mode::Locations(title, locations, next);
                }
            },
            Mode::Recent(roots, i) => match key.code {
                Esc => {}
                Enter => self.request_switch(roots[i].clone(), None)?,
                _ => {
                    let next = navigate(key, i, roots.len());
                    self.mode = Mode::Recent(roots, next);
                }
            },
            Mode::Browse(paths, i, purpose) => match key.code {
                Esc => {
                    if let Browser::Folder(setup) = purpose {
                        self.mode = Mode::Create(setup);
                    }
                }
                Enter if i == 0 && matches!(purpose, Browser::Folder(_)) => {
                    if let Browser::Folder(mut setup) = purpose {
                        setup.directory = paths[0].clone();
                        self.mode = Mode::Create(setup);
                    }
                }
                Enter if paths[i].is_dir() => self.browse(&paths[i].canonicalize()?, purpose)?,
                Enter if matches!(purpose, Browser::Project) => {
                    self.request_switch(paths[i].parent().unwrap().to_owned(), None)?
                }
                Enter => self.open(&paths[i])?,
                _ => {
                    let next = navigate(key, i, paths.len());
                    self.mode = Mode::Browse(paths, next, purpose);
                }
            },
            Mode::Switch(path, template) => match letter {
                'y' => {
                    self.save_all()?;
                    self.switch(path, template)?;
                }
                'n' => self.switch(path, template)?,
                _ if key.code == Esc => {}
                _ => self.mode = Mode::Switch(path, template),
            },
            Mode::Confirm(a) => match letter {
                'y' => {
                    if a == Quit {
                        self.save_all()?
                    } else {
                        self.windows[self.active].save()?
                    }
                    self.close(a);
                }
                'n' => self.close(a),
                _ if key.code == Esc => {}
                _ => self.mode = Mode::Confirm(a),
            },
            Mode::Prompt(a, mut s) => match key.code {
                Esc => {}
                Enter => self.submit(a, s)?,
                _ => {
                    match key.code {
                        Backspace => {
                            s.pop();
                        }
                        Char(c) => s.push(c),
                        _ => {}
                    }
                    self.mode = Mode::Prompt(a, s);
                }
            },
            Mode::Info(title, msg, scroll) => {
                if !matches!(key.code, Esc | Enter | F(1)) {
                    // The renderer knows how many rows the wrapped text occupies.
                    let row = navigate(key, scroll as usize, u16::MAX as usize + 1);
                    self.mode = Mode::Info(title, msg, row as u16);
                }
            }
        }
        Ok(())
    }

    fn paste(&mut self, s: String) {
        match &mut self.mode {
            Mode::Edit if !self.debug.active() => {
                if let Some(w) = self.windows.get_mut(self.active) {
                    w.edit(|text| text.insert_str(s));
                }
            }
            Mode::Help(viewer) => viewer.paste(&s),
            Mode::Create(setup) => setup.name.push_str(s.lines().next().unwrap_or("")),
            Mode::Prompt(_, line) => line.push_str(s.lines().next().unwrap_or("")),
            _ => {}
        }
    }
}

fn navigate(key: KeyEvent, i: usize, n: usize) -> usize {
    match key.code {
        Up => i.saturating_sub(1),
        Down => (i + 1).min(n - 1),
        Home => 0,
        End => n - 1,
        PageUp => i.saturating_sub(8),
        PageDown => (i + 8).min(n - 1),
        _ => i,
    }
}

// Give interactive programs the actual terminal, including stdin and normal Ctrl+C.
fn run_console(terminal: &mut DefaultTerminal, command: Option<Command>) -> io::Result<()> {
    terminal.show_cursor()?;
    execute!(
        io::stdout(),
        DisableMouseCapture,
        DisableBracketedPaste,
        LeaveAlternateScreen
    )?;
    disable_raw_mode()?;
    if let Some(mut cmd) = command {
        let args = cmd
            .get_args()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        println!("\n$ cargo {args}");
        match cmd.status() {
            Ok(status) => println!("\n{status}"),
            Err(e) => println!("\n{e}"),
        }
    }
    print!("Press Enter to return to Turbo Rust. ");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    enable_raw_mode()?;
    execute!(
        io::stdout(),
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste
    )?;
    terminal.clear()
}

fn run(terminal: &mut DefaultTerminal, mut app: App) -> io::Result<()> {
    let mut mouse = mouse::Mouse::default();
    while !app.quit {
        if app.debug.live() {
            let active = app.active;
            if let Err(e) = app.poll_debugger() {
                app.debug.reset();
                app.report.status = "Debugger stopped".into();
                app.mode = Mode::Info("Debugger error".into(), e.to_string(), 0);
            }
            if active != app.active {
                mouse.cancel_drag();
            }
        }
        if let Err(e) = app.poll_lookup() {
            app.analyzer = None;
            app.mode = Mode::Info("rust-analyzer".into(), e.to_string(), 0);
        }
        terminal.draw(|f| ui::draw(f, &mut app, &mut mouse))?;
        if app.console.is_some() || matches!(app.mode, Mode::Screen) {
            app.mode = Mode::Edit;
            run_console(terminal, app.console.take())?;
            continue;
        }
        let result = if app.job.as_ref().is_some_and(|j| j.is_finished()) {
            mouse.cancel_drag();
            let job = app.job.take().unwrap();
            if let Mode::Compiling(action) = app.mode {
                app.mode = Mode::Compiled(action, job.progress(), job.started.elapsed());
            }
            let report = job
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("Build worker stopped")));
            app.report.status = "Cargo failed".into();
            if report.is_err() {
                app.debug.reset();
            }
            report.and_then(|report| {
                app.report = report;
                app.start_debugger()?;
                if app.report.status != "Success" && matches!(app.mode, Mode::Compiled(..)) {
                    app.mode = Mode::Edit;
                }
                if app.report.status == "Failed" && matches!(app.mode, Mode::Edit) {
                    if app.report.issues.is_empty() {
                        app.action(Log)?;
                    } else {
                        app.jump(0)?;
                    }
                }
                Ok(())
            })
        } else {
            let event = loop {
                if app.job.as_ref().is_some_and(|j| j.is_finished())
                    || ((app.job.is_some()
                        || app.debug.live()
                        || matches!(app.mode, Mode::Lookup(..)))
                        && !event::poll(Duration::from_millis(50))?)
                {
                    break None;
                }
                let input = event::read()?;
                if matches!(input, Event::Mouse(m) if m.kind == MouseEventKind::Moved)
                    && !matches!(app.mode, Mode::Menu(_, Some(_)) | Mode::Local(..))
                {
                    continue;
                }
                break Some(input);
            };
            let Some(event) = event else { continue };
            if !matches!(event, Event::Mouse(_)) {
                mouse.cancel_drag();
            }
            match event {
                Event::Mouse(m) => mouse.handle(&mut app, m),
                Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                Event::Paste(s) => {
                    app.paste(s);
                    Ok(())
                }
                _ => Ok(()),
            }
        };
        if let Err(e) = result {
            app.mode = Mode::Info("Error".into(), e.to_string(), 0);
        }
    }
    app.save_desktop()
}

fn main() -> io::Result<()> {
    let start = match env::args_os().nth(1) {
        Some(arg) if arg == "--version" || arg == "-V" => {
            println!("turbo-rust {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some(arg) if arg == "--help" || arg == "-h" => {
            println!(
                "Turbo Rust {}\nUsage: turbo-rust [PROJECT_OR_FILE]\nF1 help   Esc menus   Ctrl+Q quit",
                env!("CARGO_PKG_VERSION")
            );
            return Ok(());
        }
        Some(path) => PathBuf::from(path),
        None => env::current_dir()?,
    };
    let mut app = App::new(&start)?;
    app.state_dir = desktop::state_dir();
    app.restore_desktop(start.is_file().then_some(&start));
    ctrlc::set_handler(|| {}).map_err(io::Error::other)?;
    let mut terminal = ratatui::init();
    let result = execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)
        .and_then(|()| run(&mut terminal, app));
    let _ = execute!(io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn local_menu_go_to_line_is_one_based_and_read_only() -> io::Result<()> {
        let tmp = tempdir()?;
        let path = tmp.path().join("menu.rs");
        fs::write(&path, "one\ntwo\nthree")?;
        let mut app = App::new(&path)?;
        for key in [Esc, Char('e'), Char('l'), Char('g'), Char('3'), Enter] {
            app.key(KeyEvent::new(key, KeyModifiers::NONE))?;
        }
        assert_eq!(app.windows[0].text.cursor(), (2, 0));
        assert!(app.submit(GoLine, "0".into()).is_err());
        assert!(app.submit(GoLine, "4".into()).is_err());
        assert!(!app.windows[0].dirty);
        Ok(())
    }

    #[test]
    fn preserves_crlf_and_refuses_external_changes() -> io::Result<()> {
        let dir = tempdir()?;
        let path = dir.path().join("module.rs");
        fs::write(&path, "one\r\ntwo\r\n")?;
        let mut w = Editor::open(&path)?;
        w.dirty = w.text.insert_str("// ");
        w.save()?;
        assert_eq!(fs::read_to_string(&path)?, "// one\r\ntwo\r\n");
        w.newline();
        fs::write(&path, "outside edit")?;
        assert!(w.save().is_err());
        assert!(w.dirty);
        assert_eq!(fs::read_to_string(path)?, "outside edit");
        Ok(())
    }

    #[test]
    fn switching_files_keeps_the_selected_example() -> io::Result<()> {
        // Cargo packages the IDE separately from its sibling BGI crate.
        let tmp = tempdir()?;
        let root = tmp.path();
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers=['bgi']\nresolver='3'\n",
        )?;
        fs::create_dir_all(root.join("bgi/examples"))?;
        fs::create_dir(root.join("bgi/src"))?;
        fs::write(
            root.join("bgi/Cargo.toml"),
            "[package]\nname='bgi'\nversion='0.1.0'\nedition='2024'\n",
        )?;
        fs::write(root.join("bgi/src/lib.rs"), "")?;
        let example = root.join("bgi/examples/scope.rs");
        fs::write(&example, "fn main() {}")?;
        let mut app = App::new(&example)?;
        app.action(Manifest)?;
        app.action(Next)?;
        assert_eq!(app.windows.len(), 2);
        let command = app.project.command("run")?;
        let args = command.get_args().collect::<Vec<_>>();
        assert_eq!(args, ["run", "-p", "bgi", "--example", "scope"]);
        app.key(KeyEvent::new(Esc, KeyModifiers::NONE))?;
        app.key(KeyEvent::new(Char('r'), KeyModifiers::NONE))?;
        app.key(KeyEvent::new(Char('r'), KeyModifiers::NONE))?;
        assert_eq!(app.console.unwrap().get_args().collect::<Vec<_>>(), args);
        Ok(())
    }

    #[test]
    fn quit_from_a_dialog_still_protects_edits() -> io::Result<()> {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR")))?;
        app.key(KeyEvent::new(Char('z'), KeyModifiers::NONE))?;
        app.action(Find)?;
        app.key(KeyEvent::new(Char('q'), KeyModifiers::CONTROL))?;
        assert!(matches!(app.mode, Mode::Confirm(Quit)));
        app.key(KeyEvent::new(Esc, KeyModifiers::NONE))?;
        assert!(!app.quit && app.windows[0].dirty);
        Ok(())
    }

    #[test]
    fn inspect_key_never_runs_a_command_or_edits_text() -> io::Result<()> {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR")))?;
        let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
        for code in [Esc, Char('h'), Char('i')] {
            app.key(plain(code))?;
        }
        for key in [
            KeyEvent::new(Char('x'), KeyModifiers::ALT),
            KeyEvent::new(Char('q'), KeyModifiers::CONTROL),
            plain(Char('≈')),
            plain(F(9)),
        ] {
            app.key(key)?;
            assert!(matches!(app.mode, Mode::Inspect(Some(last)) if last == key));
        }
        assert!(!app.quit && app.job.is_none() && !app.windows[0].dirty);
        app.key(plain(Esc))?;
        app.key(plain(Char('≈')))?;
        assert!(app.windows[0].text.lines()[0].starts_with('≈'));
        app.key(plain(Esc))?;
        app.key(plain(Char('x')))?;
        assert!(matches!(app.mode, Mode::Confirm(Quit)));
        Ok(())
    }

    #[test]
    fn check_finds_the_error_in_a_different_module() -> io::Result<()> {
        let dir = tempdir()?;
        let root = dir.path();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='broken'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
        )?;
        fs::create_dir(root.join("src"))?;
        fs::write(root.join("src/main.rs"), "mod other; fn main() {}")?;
        fs::write(root.join("src/other.rs"), "fn bad() {\n    missing();\n}")?;
        let mut app = App::new(root)?;
        app.report = project::Build::start(app.project.command("check")?)?
            .join()
            .unwrap()?;
        assert_eq!(app.report.status, "Failed");
        assert!(app.report.issues[0].error);
        app.jump(0)?;
        let w = &app.windows[app.active];
        assert!(w.path.ends_with("src/other.rs"));
        assert_eq!(w.text.cursor(), (1, 4));
        Ok(())
    }
}
