// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! On-demand, workspace-local source navigation through rust-analyzer.
use crate::{App, Editor, Mode, menu::Action, stdio::Transport};
use ratatui_textarea::CursorMove;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use url::Url;

fn uri(path: &Path) -> io::Result<String> {
    Url::from_file_path(path)
        .map(String::from)
        .map_err(|_| io::Error::other("Expected an absolute path"))
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Location {
    path: PathBuf,
    row: usize,
    // The LSP default encoding is UTF-16. TextArea counts Unicode scalars.
    utf16: usize,
}

impl Location {
    fn current(editor: &Editor) -> Self {
        let pos = editor.text.cursor();
        let (row, col) = (pos.0, pos.1);
        let utf16 = editor.text.lines()[row]
            .chars()
            .take(col)
            .map(char::len_utf16)
            .sum();
        Self {
            path: editor.path.clone(),
            row,
            utf16,
        }
    }

    fn parse(item: &Value) -> Option<Self> {
        let uri = item["uri"].as_str()?;
        let path = Url::parse(uri).ok()?.to_file_path().ok()?;
        let start = &item["range"]["start"];
        Some(Self {
            path,
            row: start["line"].as_u64()?.try_into().ok()?,
            utf16: start["character"].as_u64()?.try_into().ok()?,
        })
    }

    fn cursor(&self, editor: &Editor) -> CursorMove {
        let mut units = self.utf16;
        let row = self.row.min(editor.text.lines().len() - 1);
        let col = editor.text.lines()[row]
            .chars()
            .take_while(|ch| {
                if units < ch.len_utf16() {
                    return false;
                }
                units -= ch.len_utf16();
                true
            })
            .count();
        let coord = |n| u16::try_from(n).unwrap_or(u16::MAX);
        CursorMove::Jump(coord(row), coord(col))
    }

    pub fn label(&self, root: &Path) -> String {
        let file = self.path.strip_prefix(root).unwrap_or(&self.path);
        format!("{}:{}:{}", file.display(), self.row + 1, self.utf16 + 1)
    }
}

enum Phase {
    Starting,
    Indexing,
    Ready,
    Sent,
}

pub struct Server {
    pipe: Transport,
    phase: Phase,
    version: u64,
    docs: BTreeMap<String, String>,
}

impl Server {
    fn start(root: &Path) -> io::Result<Self> {
        let program = env::var_os("TURBO_RUST_ANALYZER").unwrap_or_else(|| "rust-analyzer".into());
        let mut pipe = Transport::start(Command::new(program).current_dir(root))
            .map_err(|e| io::Error::other(format!("Cannot start rust-analyzer. Install it with rustup component add rust-analyzer or set TURBO_RUST_ANALYZER. {e}")))?;
        pipe.send(json!({
            "jsonrpc":"2.0", "id":0, "method":"initialize",
            "params":{
                "processId":std::process::id(), "rootUri":uri(root)?,
                "capabilities":{"experimental":{"serverStatusNotification":true}},
                "initializationOptions":{
                    "checkOnSave":false, "diagnostics":{"enable":false},
                    "cargo":{"buildScripts":{"enable":false}}, "procMacro":{"enable":false},
                    "cachePriming":{"enable":false}
                }
            }
        }))?;
        Ok(Self {
            pipe,
            phase: Phase::Starting,
            version: 0,
            docs: BTreeMap::new(),
        })
    }

    fn query(&mut self, action: Action, windows: &[Editor], active: usize) -> io::Result<()> {
        self.version += 1;
        let version = self.version;
        let mut docs = BTreeMap::new();
        for w in windows.iter().filter(|w| is_rust(w)) {
            let uri = uri(&w.path)?;
            let text = w.text.lines().join("\n");
            let doc = json!({"uri":uri, "version":version});
            match self.docs.remove(&uri) {
                None => self.pipe.send(json!({
                    "jsonrpc":"2.0", "method":"textDocument/didOpen",
                    "params":{"textDocument":{"uri":uri, "languageId":"rust","version":version,"text":text}}
                }))?,
                Some(old) if old != text => self.pipe.send(json!({
                    "jsonrpc":"2.0", "method":"textDocument/didChange",
                    "params":{"textDocument":doc,"contentChanges":[{"text":text}]}
                }))?,
                _ => {}
            }
            docs.insert(uri, text);
        }
        for uri in self.docs.keys() {
            self.pipe.send(json!({
                "jsonrpc":"2.0", "method":"textDocument/didClose",
                "params":{"textDocument":{"uri":uri}}
            }))?;
        }
        self.docs = docs;
        let pos = Location::current(&windows[active]);
        let mut params = json!({
            "textDocument":{"uri":uri(&pos.path)?},
            "position":{"line":pos.row, "character":pos.utf16}
        });
        let method = if action == Action::References {
            params["context"] = json!({"includeDeclaration":false});
            "textDocument/references"
        } else {
            "textDocument/definition"
        };
        self.pipe
            .send(json!({"jsonrpc":"2.0","id":version,"method":method,"params":params}))?;
        self.phase = Phase::Sent;
        Ok(())
    }

    fn poll(
        &mut self,
        action: Action,
        windows: &[Editor],
        active: usize,
    ) -> io::Result<Option<Vec<Location>>> {
        while let Some(msg) = self.pipe.next()? {
            if let Some(method) = msg["method"].as_str() {
                if !msg["id"].is_null() {
                    self.pipe.send(json!({"jsonrpc":"2.0","id":msg["id"],
                        "error":{"code":-32601,"message":"Unsupported client method"}}))?;
                } else if method == "experimental/serverStatus"
                    && !matches!(self.phase, Phase::Sent)
                {
                    self.phase = if msg["params"]["quiescent"] == true {
                        Phase::Ready
                    } else {
                        Phase::Indexing
                    };
                }
                continue;
            }
            if let Some(error) = msg["error"]["message"].as_str() {
                return Err(io::Error::other(error.to_owned()));
            }
            if msg["id"] == 0 && matches!(self.phase, Phase::Starting) {
                self.pipe
                    .send(json!({"jsonrpc":"2.0", "method":"initialized","params":{}}))?;
                self.phase = Phase::Indexing;
            } else if msg["id"] == self.version && matches!(self.phase, Phase::Sent) {
                self.phase = Phase::Ready;
                let result = &msg["result"];
                let mut locations: Vec<_> = match result.as_array() {
                    Some(items) => items.iter().filter_map(Location::parse).collect(),
                    None => Location::parse(result).into_iter().collect(),
                };
                locations.sort();
                locations.dedup();
                return Ok(Some(locations));
            }
        }
        if matches!(self.phase, Phase::Ready) {
            self.query(action, windows, active)?;
        }
        Ok(None)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self
            .pipe
            .send(json!({"jsonrpc":"2.0","id":self.version+1,"method":"shutdown","params":null}));
        let _ = self
            .pipe
            .send(json!({"jsonrpc":"2.0","method":"exit","params":null}));
    }
}

fn is_rust(w: &Editor) -> bool {
    w.path.extension().is_some_and(|s| s == "rs")
}

impl App {
    pub fn lookup(&mut self, action: Action) -> io::Result<()> {
        if self.job.is_some() || self.debug.active() {
            return Err(io::Error::other(
                "Finish the build or reset the debugger before navigating",
            ));
        }
        if !self.windows.get(self.active).is_some_and(is_rust) {
            return Err(io::Error::other("Open a Rust source file first"));
        }
        if self.analyzer.is_none() {
            self.analyzer = Some(Server::start(&self.project.root)?);
        }
        self.mode = Mode::Lookup(action, Instant::now());
        Ok(())
    }

    pub fn poll_lookup(&mut self) -> io::Result<()> {
        let Mode::Lookup(action, start) = self.mode else {
            return Ok(());
        };
        if start.elapsed() > Duration::from_secs(45) {
            return Err(io::Error::other("Timed out waiting for rust-analyzer"));
        }
        let Some(locations) =
            self.analyzer
                .as_mut()
                .unwrap()
                .poll(action, &self.windows, self.active)?
        else {
            return Ok(());
        };
        self.mode = Mode::Edit;
        let title = if action == Action::References {
            "References"
        } else {
            "Definitions"
        };
        match locations.as_slice() {
            [] => self.mode = Mode::Info(title.into(), "No matches at the cursor.".into(), 0),
            [only] if action == Action::Definition => self.visit(only, true)?,
            _ => self.mode = Mode::Locations(title, locations, 0),
        }
        Ok(())
    }

    pub fn visit(&mut self, location: &Location, remember: bool) -> io::Result<()> {
        let source = self.windows.get(self.active).map(Location::current);
        if let Some(i) = self.windows.iter().position(|w| w.path == location.path) {
            self.focus(i);
        } else {
            self.open(&location.path)?;
        }
        if remember
            && let Some(origin) = source
            && origin != *location
        {
            if self.history.len() == 100 {
                self.history.remove(0);
            }
            self.history.push(origin);
        }
        let w = &mut self.windows[self.active];
        w.text.cancel_selection();
        w.text.move_cursor(location.cursor(w));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use std::{fs, thread};

    #[test]
    fn file_uris_and_utf16_offsets_round_trip() {
        let path = env::temp_dir().join("π #100%.rs");
        let mut w = Editor::new(path.clone(), Some("a🦀x".into()));
        w.text.move_cursor(CursorMove::Jump(0, 2));
        let current = Location::current(&w);
        assert_eq!(current.utf16, 3);
        let loc = Location::parse(
            &json!({"uri":uri(&path).unwrap(), "range":{"start":{"line":0,"character":3}}}),
        )
        .unwrap();
        assert_eq!(loc, current);
        w.text.move_cursor(CursorMove::Head);
        w.text.move_cursor(loc.cursor(&w));
        assert_eq!(w.text.cursor(), (0, 2));
    }

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn source_menu_and_shortcuts_agree() {
        for (letter, modifier, action) in [
            ('d', KeyModifiers::NONE, Action::Definition),
            ('r', KeyModifiers::SHIFT, Action::References),
            ('b', KeyModifiers::CONTROL, Action::Back),
        ] {
            let k = KeyEvent::new(KeyCode::F(12), modifier);
            assert_eq!(crate::menu::shortcut(k, false), Some(action));
            let menu = crate::MENUS.iter().find(|m| m.0 == "Search").unwrap().1;
            assert_eq!(
                menu.iter()
                    .find(|m| crate::mnemonic(m.1) == letter)
                    .unwrap()
                    .0,
                action
            );
        }
    }

    fn search(app: &mut App, letter: char) -> io::Result<()> {
        for code in [KeyCode::Esc, KeyCode::Char('s'), KeyCode::Char(letter)] {
            app.key(key(code))?;
        }
        while matches!(app.mode, Mode::Lookup(..)) {
            app.poll_lookup()?;
            thread::sleep(Duration::from_millis(15));
        }
        if let Mode::Info(_, msg, _) = &app.mode {
            return Err(io::Error::other(msg.clone()));
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires rust-analyzer on PATH"]
    fn live_analyzer_tracks_unsaved_edits_and_returns_to_the_caller() -> io::Result<()> {
        let dir = tempfile::Builder::new().prefix("nav test ").tempdir()?;
        let root = dir.path().canonicalize()?;
        fs::create_dir(root.join("src"))?;
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='demo'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
        )?;
        let file = root.join("src/main.rs");
        let module = root.join("src/calc.rs");
        fs::write(&file, "mod calc;\nfn main() {}\n")?;
        fs::write(&module, "pub fn double() {}\n")?;
        let mut app = App::new(&file)?;
        let w = &mut app.windows[0];
        w.text.move_cursor(CursorMove::Jump(1, 11));
        w.dirty = w.text.insert_str("/* 🦀 */ calc::double();");
        w.text.move_cursor(CursorMove::Jump(1, 25));
        let origin = Location::current(w);
        search(&mut app, 'd')?;
        assert_eq!(app.windows[app.active].path, module);
        assert_eq!(app.windows[app.active].text.cursor(), (0, 7));
        search(&mut app, 'b')?;
        assert_eq!(Location::current(&app.windows[app.active]), origin);
        let w = &mut app.windows[app.active];
        w.text.move_cursor(CursorMove::End);
        w.text.move_cursor(CursorMove::Back);
        w.text.insert_str("\ncalc::double();");
        w.text.move_cursor(CursorMove::Jump(2, 7));
        search(&mut app, 'r')?;
        let Mode::Locations(_, hits, _) = &app.mode else {
            panic!("expected references")
        };
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0], origin);
        app.key(key(KeyCode::Enter))?;
        assert_eq!(Location::current(&app.windows[app.active]), origin);
        assert_eq!(fs::read_to_string(file)?, "mod calc;\nfn main() {}\n");
        Ok(())
    }
}
