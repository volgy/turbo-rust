// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

mod dap;
pub mod inspect;
use crate::{
    App, Mode,
    menu::Action::{self, *},
    project,
};
use inspect::{Frame, Inspector};
use ratatui_textarea::CursorMove;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

pub type Points = BTreeMap<PathBuf, BTreeSet<usize>>;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Location {
    pub path: PathBuf,
    pub line: usize, // one-based in DAP and in the desktop file
}

enum Start {
    Run,
    To(Location),
}

#[derive(Default)]
pub struct Debugger {
    pub points: Points,
    pub inspect: Inspector,
    pub location: Option<Location>,
    pub output: String,
    pending: Option<Start>,
    session: Option<Session>,
    focus_stop: bool,
}

struct Session {
    client: dap::Client,
    root: PathBuf,
    program: PathBuf,
    temporary: Option<Location>,
    launching: Option<Instant>,
    paused: Option<u64>,
    // Only resume once LLDB has acknowledged the sent breakpoint list.
    configuring: bool,
    sent: BTreeMap<u64, (PathBuf, Vec<usize>)>,
    trace: Option<u64>,
    reason: String,
    exit: Option<i64>,
}

fn breakpoint_lines(points: &Points, path: &Path, temporary: Option<&Location>) -> Vec<usize> {
    let mut lines = points.get(path).cloned().unwrap_or_default();
    if let Some(extra) = temporary.filter(|p| p.path == path) {
        lines.insert(extra.line);
    }
    lines.into_iter().collect()
}

impl Session {
    fn sync(&mut self, points: &Points, path: &Path) -> io::Result<()> {
        let lines = breakpoint_lines(points, path, self.temporary.as_ref());
        let bps: Vec<_> = lines.iter().map(|line| json!({"line":line})).collect();
        let seq = self.client.request(
            "setBreakpoints",
            json!({
                "source":{"path":path}, "breakpoints":bps
            }),
        )?;
        self.sent.insert(seq, (path.to_owned(), lines));
        Ok(())
    }

    fn resume(&mut self, action: Action, to: Option<Location>, points: &Points) -> io::Result<()> {
        if self.trace.is_some() || self.temporary.is_some() {
            return Err(io::Error::other("Waiting for LLDB"));
        }
        let thread = self
            .paused
            .ok_or_else(|| io::Error::other("Program is running. Ctrl+F2 resets it."))?;
        if let Some(target) = to {
            let path = target.path.clone();
            self.temporary = Some(target);
            return self.sync(points, &path);
        }
        let command = match action {
            StepInto => "stepIn",
            StepOver => "next",
            StepOut => "stepOut",
            _ => "continue",
        };
        self.client.request(command, json!({"threadId":thread}))?;
        self.paused = None;
        Ok(())
    }

    fn acknowledge(
        &mut self,
        packet: &Value,
        points: &Points,
        output: &mut String,
    ) -> io::Result<Update> {
        let Some((path, lines)) = packet["request_seq"]
            .as_u64()
            .and_then(|seq| self.sent.remove(&seq))
        else {
            return Ok(Update::None);
        };
        for (i, line) in lines.into_iter().enumerate() {
            let bp = &packet["body"]["breakpoints"][i];
            let temp = self
                .temporary
                .as_ref()
                .is_some_and(|t| t.path == path && t.line == line);
            if bp["verified"] != true {
                let note = bp["message"].as_str().unwrap_or("No debug location");
                let message = format!("{}:{line} • {note}", path.display());
                append(output, &format!("Unresolved breakpoint: {message}\n"));
                if temp {
                    if self.configuring {
                        return Err(io::Error::other(message));
                    }
                    self.temporary = None;
                    self.sync(points, &path)?;
                    return Ok(Update::Rejected(message));
                }
            } else if let Some(actual) = bp["line"].as_u64()
                && actual != line as u64
            {
                let file = path.strip_prefix(&self.root).unwrap_or(&path);
                append(
                    output,
                    &format!("{}:{line} resolves to line {actual}\n", file.display()),
                );
            }
        }
        if self.sent.is_empty() {
            if self.configuring {
                self.finish_configuration()?;
            } else if self.temporary.is_some()
                && let Some(thread) = self.paused.take()
            {
                self.client
                    .request("continue", json!({"threadId":thread}))?;
                return Ok(Update::Running);
            }
        }
        Ok(Update::None)
    }

    fn finish_configuration(&mut self) -> io::Result<()> {
        self.configuring = false;
        self.client.request("configurationDone", json!({}))?;
        Ok(())
    }

    fn handle(
        &mut self,
        packet: Value,
        points: &Points,
        output: &mut String,
    ) -> io::Result<Update> {
        let kind = packet["event"]
            .as_str()
            .or_else(|| packet["command"].as_str())
            .unwrap_or("");
        let body = &packet["body"];
        if packet["success"] == false {
            let problem = packet["message"]
                .as_str()
                .or_else(|| body["error"]["format"].as_str())
                .unwrap_or("Request failed");
            return Err(io::Error::other(format!("LLDB {kind}: {problem}")));
        }
        match kind {
            "initialize" => {
                self.client.request(
                    "launch",
                    json!({
                        "program":self.program, "cwd":self.root, "stopOnEntry":false
                    }),
                )?;
            }
            "initialized" => {
                self.configuring = true;
                let mut paths: BTreeSet<_> = points.keys().cloned().collect();
                if let Some(temp) = &self.temporary {
                    paths.insert(temp.path.clone());
                }
                for path in paths {
                    self.sync(points, &path)?;
                }
                if self.sent.is_empty() {
                    self.finish_configuration()?;
                }
            }
            "configurationDone" => {
                self.launching = None;
                return Ok(Update::Running);
            }
            "setBreakpoints" => return self.acknowledge(&packet, points, output),
            "output" => {
                if let Some(s) = body["output"].as_str() {
                    append(output, s);
                }
            }
            "stopped" => {
                self.launching = None;
                let id = body["threadId"]
                    .as_u64()
                    .ok_or_else(|| io::Error::other("LLDB stopped without a thread"))?;
                self.reason = body["reason"].as_str().unwrap_or("stopped").to_owned();
                self.paused = Some(id);
                if let Some(temp) = self.temporary.take() {
                    self.sync(points, &temp.path)?;
                }
                self.trace = Some(self.client.request(
                    "stackTrace",
                    json!({"threadId":id,"startFrame":0,"levels":64}),
                )?);
            }
            "stackTrace" if self.trace == packet["request_seq"].as_u64() => {
                self.trace = None;
                return Ok(Update::Stopped(
                    Frame::parse(body, &self.root),
                    self.reason.clone(),
                ));
            }
            "exited" => self.exit = body["exitCode"].as_i64(),
            "terminated" => return Ok(Update::Done(self.exit)),
            _ => {}
        }
        Ok(Update::None)
    }
}

enum Update {
    None,
    Running,
    Rejected(String),
    Stopped(Vec<Frame>, String),
    Done(Option<i64>),
}

fn append(output: &mut String, s: &str) {
    // Keep output bounded and remove terminal control characters.
    output.extend(
        s.chars()
            .filter(|&c| c == '\n' || c == '\t' || !c.is_control()),
    );
    const LIMIT: usize = 128 * 1024;
    if output.len() > LIMIT {
        output.drain(..output.ceil_char_boundary(output.len() - LIMIT));
    }
}

impl Debugger {
    pub fn active(&self) -> bool {
        self.pending.is_some() || self.session.is_some()
    }
    pub fn live(&self) -> bool {
        self.session.is_some()
    }
    pub fn paused(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.paused.is_some())
    }

    pub fn reset(&mut self) {
        self.inspect.clear_stop();
        self.pending = None;
        self.session = None;
        self.location = None;
        self.focus_stop = false;
    }

    fn toggle(&mut self, path: &Path, line: usize) -> io::Result<bool> {
        let lines = self.points.entry(path.to_owned()).or_default();
        let added = lines.insert(line);
        if !added {
            lines.remove(&line);
            if lines.is_empty() {
                self.points.remove(path);
            }
        }
        if let Some(session) = &mut self.session
            && (session.launching.is_none() || session.configuring)
        {
            session.sync(&self.points, path)?;
        }
        Ok(added)
    }
}

impl App {
    pub fn toggle_breakpoint(&mut self, i: usize, line: usize) -> io::Result<()> {
        let w = self
            .windows
            .get(i)
            .ok_or_else(|| io::Error::other("Open a Rust source file first"))?;
        if w.path.extension().is_none_or(|s| s != "rs") {
            return Err(io::Error::other("Choose a Rust source line"));
        }
        let added = self.debug.toggle(&w.path, line)?;
        if !self.debug.active() {
            let verb = if added { "Set" } else { "Cleared" };
            self.report.status = format!("{verb} breakpoint on line {line} • Esc D R  Debug");
        }
        Ok(())
    }

    pub fn debug_action(&mut self, action: Action) -> io::Result<()> {
        if action == Reset {
            self.debug.reset();
            self.report.status = "Debug session reset".into();
            return Ok(());
        }
        let to = if action == RunTo {
            let w = self
                .windows
                .get(self.active)
                .ok_or_else(|| io::Error::other("Open a source file first"))?;
            if w.path.extension().is_none_or(|s| s != "rs") {
                return Err(io::Error::other("Choose a Rust source line"));
            }
            Some(Location {
                path: w.path.clone(),
                line: w.text.cursor().0 + 1,
            })
        } else {
            None
        };
        if let Some(session) = &mut self.debug.session {
            session.resume(action, to, &self.debug.points)?;
            if action == RunTo {
                self.report.status = "Setting temporary breakpoint ...".into();
            } else {
                self.debug.inspect.clear_stop();
                self.debug.location = None;
                self.debug.focus_stop = false;
                self.report.status = "Running".into();
            }
            return Ok(());
        }
        if self.job.is_some() {
            return Err(io::Error::other("Cargo is still running"));
        }
        if action == StepOut {
            return Err(io::Error::other("Step out requires a paused program"));
        }
        let cmd = self.project.command("debug")?;
        self.save_all()?;
        let start = if let Some(target) = to {
            Start::To(target)
        } else if matches!(action, StepInto | StepOver) {
            let path = self.project.target().unwrap().source.clone();
            let source = fs::read_to_string(&path)?;
            let main =
                regex::Regex::new(r"^\s*(?:(?:pub|async|unsafe)\s+)*fn\s+main\s*\(").unwrap();
            let line = source
                .lines()
                .position(|s| main.is_match(s))
                .ok_or_else(|| {
                    io::Error::other("Cannot find fn main. Use Debug > Run to cursor.")
                })?
                + 1;
            Start::To(Location { path, line })
        } else {
            Start::Run
        };
        self.zoom = false;
        self.debug.output.clear();
        self.debug.pending = Some(start);
        self.report = project::Report {
            status: "Building for LLDB ...".into(),
            ..Default::default()
        };
        self.job = Some(thread::spawn(move || project::build(cmd)));
        Ok(())
    }

    pub fn start_debugger(&mut self) -> io::Result<()> {
        let Some(start) = self.debug.pending.take() else {
            return Ok(());
        };
        if self.report.status != "Success" {
            return Ok(());
        }
        let program = self
            .report
            .executable
            .clone()
            .ok_or_else(|| io::Error::other("Cargo did not report a debug executable"))?;
        let root = self.project.root.clone();
        self.report.status = "Could not start LLDB".into();
        let client = dap::Client::start(&root)?;
        self.report.status = "Starting LLDB ...".into();
        self.debug.session = Some(Session {
            client,
            configuring: false,
            sent: BTreeMap::new(),
            trace: None,
            root,
            program,
            temporary: match start {
                Start::Run => None,
                Start::To(p) => Some(p),
            },
            launching: Some(Instant::now()),
            paused: None,
            reason: String::new(),
            exit: None,
        });
        Ok(())
    }

    pub fn poll_debugger(&mut self) -> io::Result<()> {
        let Some(session) = &mut self.debug.session else {
            return Ok(());
        };
        if session
            .launching
            .is_some_and(|t| t.elapsed() > Duration::from_secs(90))
        {
            return Err(io::Error::other(
                "LLDB launch timed out. Check developer tool permissions.",
            ));
        }
        for _ in 0..64 {
            let Some(msg) = session.client.next()? else {
                break;
            };
            if matches!(
                msg["command"].as_str(),
                Some("scopes" | "variables" | "evaluate")
            ) {
                self.debug.inspect.receive(&mut session.client, &msg)?;
                continue;
            }
            match session.handle(msg, &self.debug.points, &mut self.debug.output)? {
                Update::None => {}
                Update::Running => {
                    self.debug.inspect.clear_stop();
                    self.debug.location = None;
                    self.debug.focus_stop = false;
                    self.report.status = "Running".into();
                }
                Update::Rejected(message) => {
                    self.report.status = "Paused • No executable code at cursor".into();
                    self.mode = Mode::Info("Run to cursor".into(), message, 0);
                }
                Update::Stopped(frames, reason) => {
                    self.debug.inspect.frames = frames;
                    self.debug.inspect.select(&mut session.client, 0)?;
                    let top = self.debug.inspect.frame();
                    let location = top.and_then(|f| f.source.clone());
                    self.report.status = format!(
                        "Paused • {reason} • {}",
                        top.map_or("unknown", |f| f.name.as_str())
                    );
                    self.debug.focus_stop = location.is_some();
                    if location.is_none() {
                        self.report.status =
                            "Paused outside available source • Shift+F8 steps out".into();
                    }
                    self.debug.location = location;
                }
                Update::Done(code) => {
                    self.report.status = code.map_or("Debug session ended".into(), |n| {
                        format!("Program exited ({n})")
                    });
                    self.report.status.push_str(" • Esc D O  Output");
                    self.debug.reset();
                    return Ok(());
                }
            }
        }
        if self.debug.focus_stop && matches!(self.mode, Mode::Edit | Mode::DebugPane) {
            self.debug.focus_stop = false;
            let at = self.debug.location.as_ref().unwrap().clone();
            self.goto_debug_line(&at)?;
        }
        Ok(())
    }

    fn goto_debug_line(&mut self, at: &Location) -> io::Result<()> {
        self.open(&at.path)?;
        self.zoom = false;
        let text = &mut self.windows[self.active].text;
        text.cancel_selection();
        text.move_cursor(CursorMove::Jump(
            at.line.saturating_sub(1).min(u16::MAX as usize) as u16,
            0,
        ));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Template;
    use ratatui::crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers as Mod};

    #[test]
    fn temporary_points_merge_without_changing_saved_breakpoints() -> io::Result<()> {
        let mut debug = Debugger::default();
        let path = Path::new("src/main.rs");
        debug.toggle(path, 4)?;
        let mut target = Location {
            path: path.into(),
            line: 7,
        };
        assert_eq!(breakpoint_lines(&debug.points, path, Some(&target)), [4, 7]);
        assert!(breakpoint_lines(&debug.points, Path::new("other.rs"), Some(&target)).is_empty());
        target.line = 4;
        assert_eq!(breakpoint_lines(&debug.points, path, Some(&target)), [4]);
        assert_eq!(breakpoint_lines(&debug.points, path, None), [4]);
        debug.toggle(path, 4)?;
        assert!(debug.points.is_empty());
        Ok(())
    }

    #[test]
    fn debugger_uses_dev_target_and_reset_cancels_launch() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("demo");
        Template::Console.create(&root)?;
        let mut app = App::new(&root)?;
        app.action(Release)?;
        let cmd = app.project.command("debug")?;
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            ["build", "-p", "demo", "--bin", "demo"]
        );
        app.key(KeyEvent::new(F(8), Mod::CONTROL))?;
        assert_eq!(app.debug.points[&app.windows[0].path].len(), 1);
        app.key(KeyEvent::new(F(4), Mod::NONE))?;
        assert!(app.debug.active());
        assert!(app.action(Release).is_err());
        assert!(app.action(Paste).is_err());
        app.paste("unwanted".into());
        assert!(!app.windows[0].dirty);
        app.key(KeyEvent::new(F(2), Mod::CONTROL))?;
        app.report = app.job.take().unwrap().join().unwrap()?;
        assert!(app.report.executable.as_ref().is_some_and(|p| p.is_file()));
        app.start_debugger()?;
        assert!(!app.debug.active());
        assert!(app.project.release);
        Ok(())
    }

    #[test]
    fn a_failed_build_never_launches_an_older_executable() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("bad");
        Template::Console.create(&root)?;
        let mut app = App::new(&root)?;
        app.paste("invalid ".into());
        app.action(DebugRun)?;
        app.report = app.job.take().unwrap().join().unwrap()?;
        app.start_debugger()?;
        assert_eq!(app.report.status, "Failed");
        assert!(!app.debug.active());
        assert!(!app.report.issues.is_empty());
        Ok(())
    }

    fn wait_for(app: &mut App, until: impl Fn(&App) -> bool) -> io::Result<()> {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            app.poll_debugger()?;
            if until(app) {
                return Ok(());
            }
            assert!(
                app.debug.live() && Instant::now() < deadline,
                "{} • {}",
                app.report.status,
                app.debug.output
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    #[ignore = "requires lldb-dap and permission to debug a local child process"]
    fn live_lldb_steps_across_modules_and_captures_output() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("step_test");
        Template::Console.create(&root)?;
        fs::write(
            root.join("src/main.rs"),
            "mod math;\nfn main() {\n    let a = 5;\n    let b = math::double(a);\n    let c = math::double(b);\n    println!(\"result = {c}\");\n}\n",
        )?;
        fs::write(
            root.join("src/math.rs"),
            "pub fn double(x: i32) -> i32 {\n    let n = x * 2;\n    n\n}\n",
        )?;
        let mut app = App::new(&root)?;
        app.submit_watch("a + 3".into(), false)?;
        app.submit_watch("not_in_scope_here".into(), false)?;
        app.toggle_breakpoint(0, 4)?;
        app.action(DebugRun)?;
        app.report = app.job.take().unwrap().join().unwrap()?;
        app.start_debugger()?;
        wait_for(&mut app, |a| a.debug.location.is_some())?;
        assert_eq!(app.windows[app.active].text.cursor().0, 3);
        wait_for(&mut app, |a| {
            a.debug.inspect.watches[1].error
                && a.debug.inspect.watches[0].value == "8"
                && a.debug
                    .inspect
                    .locals
                    .iter()
                    .any(|v| v.name == "a" && v.value == "5")
        })?;
        app.action(StepInto)?;
        assert!(
            app.debug.inspect.locals.is_empty() && app.debug.inspect.watches[0].value.is_empty()
        );
        wait_for(&mut app, |a| a.debug.location.is_some())?;
        assert!(app.windows[app.active].path.ends_with("math.rs"));
        wait_for(&mut app, |a| {
            a.debug
                .inspect
                .locals
                .iter()
                .any(|v| v.name == "x" && v.value == "5")
        })?;
        app.action(CallStack)?;
        app.key(KeyEvent::new(Down, Mod::NONE))?;
        app.key(KeyEvent::new(Enter, Mod::NONE))?;
        assert!(app.windows[app.active].path.ends_with("main.rs"));
        assert!(
            app.debug
                .location
                .as_ref()
                .unwrap()
                .path
                .ends_with("math.rs")
        );
        wait_for(&mut app, |a| {
            a.debug.inspect.watches[0].value == "8"
                && a.debug
                    .inspect
                    .locals
                    .iter()
                    .any(|v| v.name == "a" && v.value == "5")
        })?;
        app.action(StepOut)?;
        wait_for(&mut app, |a| a.debug.location.is_some())?;
        assert!(app.windows[app.active].path.ends_with("main.rs"));
        app.windows[app.active]
            .text
            .move_cursor(CursorMove::Jump(5, 0));
        app.action(RunTo)?;
        wait_for(&mut app, |a| {
            a.debug.location.as_ref().is_some_and(|loc| loc.line == 6)
        })?;
        app.action(DebugRun)?;
        wait_for(&mut app, |a| !a.debug.live())?;
        assert!(
            app.debug.output.contains("result = 20"),
            "{}",
            app.debug.output
        );
        Ok(())
    }
}
