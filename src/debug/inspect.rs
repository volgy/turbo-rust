// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! DAP frame IDs and variable references are valid only while stopped.
//! The desktop keeps expression text, never debugger handles or values.
use crate::{
    App, Mode,
    menu::{
        self,
        Action::{self, *},
    },
    navigate,
};
use ratatui::crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers};

use super::{Location, dap::Client};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io, path::Path};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Locals,
    Watches,
    Stack,
}

pub struct Frame {
    id: u64,
    pub name: String,
    pub source: Option<Location>,
}

impl Frame {
    pub fn parse(body: &Value, root: &Path) -> Vec<Self> {
        body["stackFrames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|frame| {
                let line = frame["line"].as_u64().unwrap_or(0) as usize;
                let source = frame["source"]["path"]
                    .as_str()
                    .filter(|_| line > 0)
                    .and_then(|p| root.join(p).canonicalize().ok())
                    .map(|path| Location { path, line });
                Some(Self {
                    id: frame["id"].as_u64()?,
                    name: frame["name"].as_str().unwrap_or("unknown frame").into(),
                    source,
                })
            })
            .collect()
    }
}

#[derive(Default)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub ty: String,
    pub error: bool,
    reference: u64,
}

impl Variable {
    pub fn watch(expression: String) -> Self {
        Self {
            name: expression,
            ..Self::default()
        }
    }

    fn read(&mut self, data: &Value, key: &str) {
        self.value = one_line(data[key].as_str().unwrap_or(""));
        self.ty = data["type"].as_str().unwrap_or("").to_owned();
        self.reference = data["variablesReference"].as_u64().unwrap_or(0);
        self.error = false;
    }

    pub fn expandable(&self) -> bool {
        self.reference != 0
    }
}

fn one_line(s: &str) -> String {
    s.lines().next().unwrap_or("").replace('\t', " ")
}

enum Query {
    Scopes,
    Locals,
    Watch(usize),
    Children,
}

struct Children {
    name: String,
    parent_row: usize,
    values: Vec<Variable>,
    message: String,
}

#[derive(Default)]
pub struct Inspector {
    pub frames: Vec<Frame>,
    pub selected: usize,
    pub watches: Vec<Variable>,
    pub locals: Vec<Variable>,
    pub pane: Pane,
    pub row: usize,
    local_message: String,
    children: Vec<Children>,
    pending: BTreeMap<u64, Query>,
}

impl Inspector {
    pub fn clear_stop(&mut self) {
        self.frames.clear();
        self.selected = 0;
        self.clear_frame();
    }

    fn clear_frame(&mut self) {
        self.locals.clear();
        self.children.clear();
        self.pending.clear();
        self.local_message.clear();
        for watch in &mut self.watches {
            *watch = Variable::watch(std::mem::take(&mut watch.name));
        }
    }

    pub fn frame(&self) -> Option<&Frame> {
        self.frames.get(self.selected)
    }

    pub fn select(&mut self, client: &mut Client, index: usize) -> io::Result<()> {
        self.clear_frame();
        self.selected = index;
        self.row = if self.pane == Pane::Stack { index } else { 0 };
        let Some(frame) = self.frame() else {
            return Ok(());
        };
        let seq = client.request("scopes", json!({"frameId":frame.id}))?;
        self.pending.insert(seq, Query::Scopes);
        self.local_message = "Reading locals ...".into();
        for i in 0..self.watches.len() {
            self.evaluate(client, i)?;
        }
        Ok(())
    }

    pub fn evaluate(&mut self, client: &mut Client, i: usize) -> io::Result<()> {
        let Some(frame) = self.frame() else {
            return Ok(());
        };
        let seq = client.request(
            "evaluate",
            json!({
                "expression":self.watches[i].name, "frameId":frame.id, "context":"watch"
            }),
        )?;
        self.pending
            .retain(|_, q| !matches!(q,Query::Watch(n) if *n==i));
        self.pending.insert(seq, Query::Watch(i));
        self.watches[i].value = "...".into();
        Ok(())
    }

    pub fn remove_watch(&mut self) {
        if self.pane != Pane::Watches || !self.children.is_empty() || self.row >= self.watches.len()
        {
            return;
        }
        let i = self.row;
        self.watches.remove(i);
        self.pending.retain(|_, q| {
            if let Query::Watch(n) = q {
                if *n == i {
                    return false;
                }
                if *n > i {
                    *n -= 1;
                }
            }
            true
        });
        self.row = i.min(self.watches.len().saturating_sub(1));
    }

    fn variables(&mut self, client: &mut Client, reference: u64, query: Query) -> io::Result<()> {
        let seq = client.request(
            "variables",
            json!({"variablesReference":reference,"start":0,"count":256}),
        )?;
        self.pending.insert(seq, query);
        Ok(())
    }

    // Inspection failures are local to one row or scope. A failed evaluation
    // must never be treated as a failed launch or step.
    pub fn receive(&mut self, client: &mut Client, packet: &Value) -> io::Result<()> {
        let Some(query) = packet["request_seq"]
            .as_u64()
            .and_then(|id| self.pending.remove(&id))
        else {
            return Ok(()); // stale response from another stop, frame or expression
        };
        let body = &packet["body"];
        let problem = (packet["success"] == false).then(|| {
            let msg = packet["message"]
                .as_str()
                .or_else(|| body["error"]["format"].as_str())
                .unwrap_or("Unavailable");
            let msg = one_line(msg);
            msg.split_once(">:")
                .and_then(|(_, rest)| rest.split_once(": "))
                .map_or(msg.as_str(), |(_, detail)| detail)
                .to_owned()
        });
        match query {
            Query::Scopes => {
                self.local_message = problem.unwrap_or_else(|| "No locals in this frame".into());
                for scope in body["scopes"].as_array().into_iter().flatten() {
                    let name = scope["name"].as_str().unwrap_or("");
                    if (scope["presentationHint"] == "locals"
                        || matches!(name, "Locals" | "Arguments"))
                        && let Some(reference) =
                            scope["variablesReference"].as_u64().filter(|r| *r != 0)
                    {
                        self.local_message = "Reading locals ...".into();
                        self.variables(client, reference, Query::Locals)?;
                    }
                }
            }
            Query::Watch(i) => {
                let watch = &mut self.watches[i];
                if let Some(msg) = problem {
                    watch.value = msg;
                    watch.error = true;
                } else {
                    watch.read(body, "result");
                }
            }
            Query::Locals | Query::Children => {
                let (values, message) = if matches!(query, Query::Locals) {
                    (&mut self.locals, &mut self.local_message)
                } else {
                    let Some(child) = self.children.last_mut() else {
                        return Ok(());
                    };
                    (&mut child.values, &mut child.message)
                };
                *message = problem.unwrap_or_else(|| "No variables in this scope".into());
                for data in body["variables"].as_array().into_iter().flatten().take(256) {
                    let mut variable = Variable::watch(data["name"].as_str().unwrap_or("?").into());
                    variable.read(data, "value");
                    values.push(variable);
                }
            }
        }
        Ok(())
    }

    pub fn show(&mut self, pane: Pane) {
        self.children.clear();
        self.pending.retain(|_, q| !matches!(q, Query::Children));
        self.pane = pane;
        self.row = if pane == Pane::Stack {
            self.selected
        } else {
            0
        };
    }

    pub fn path(&self) -> Option<&str> {
        self.children.last().map(|c| c.name.as_str())
    }

    pub fn values(&self) -> &[Variable] {
        if let Some(child) = self.children.last() {
            return &child.values;
        }
        match self.pane {
            Pane::Locals => &self.locals,
            Pane::Watches => &self.watches,
            Pane::Stack => &[],
        }
    }

    pub fn count(&self) -> usize {
        if self.pane == Pane::Stack {
            self.frames.len()
        } else {
            self.values().len()
        }
    }

    pub fn empty_message(&self) -> &str {
        if let Some(child) = self.children.last() {
            return &child.message;
        }
        match self.pane {
            Pane::Watches => "Ins  Add a watch expression",
            Pane::Locals if !self.local_message.is_empty() => &self.local_message,
            _ => "Pause the program to inspect this view",
        }
    }

    pub fn expand(&mut self, client: &mut Client) -> io::Result<()> {
        let Some(value) = self.values().get(self.row).filter(|v| v.expandable()) else {
            return Ok(());
        };
        let reference = value.reference;
        let name = value.name.clone();
        self.variables(client, reference, Query::Children)?;
        self.children.push(Children {
            name,
            parent_row: self.row,
            values: Vec::new(),
            message: "Reading fields ...".into(),
        });
        self.row = 0;
        Ok(())
    }

    pub fn back(&mut self) {
        if let Some(prev) = self.children.pop() {
            self.pending.retain(|_, q| !matches!(q, Query::Children));
            self.row = prev.parent_row;
        }
    }
}

impl App {
    pub fn inspect_pane(&mut self, action: Action) {
        self.zoom = false;
        self.debug.inspect.show(match action {
            CallStack => Pane::Stack,
            Watches => Pane::Watches,
            _ => Pane::Locals,
        });
        self.mode = Mode::DebugPane;
    }

    pub fn submit_watch(&mut self, input: String, edit: bool) -> io::Result<()> {
        let expression = input.trim();
        if expression.is_empty() {
            return Ok(());
        }
        let inspector = &mut self.debug.inspect;
        let i = if edit && inspector.row < inspector.watches.len() {
            inspector.watches[inspector.row] = Variable::watch(expression.into());
            inspector.row
        } else if let Some(i) = inspector.watches.iter().position(|w| w.name == expression) {
            i
        } else {
            inspector.watches.push(Variable::watch(expression.into()));
            inspector.watches.len() - 1
        };
        inspector.show(Pane::Watches);
        inspector.row = i;
        self.zoom = false;
        if let Some(s) = &mut self.debug.session {
            inspector.evaluate(&mut s.client, i)?;
        }
        self.mode = if self.debug.paused() {
            Mode::Edit
        } else {
            Mode::DebugPane
        };
        Ok(())
    }

    pub fn inspector_key(&mut self, key: KeyEvent) -> io::Result<()> {
        let inspector = &mut self.debug.inspect;
        self.mode = Mode::DebugPane;
        match key.code {
            Esc => self.mode = Mode::Edit,
            F(10) => self.mode = Mode::Menu(0, None),
            Tab | BackTab => {
                let next = match (inspector.pane, key.code == Tab) {
                    (Pane::Locals, true) | (Pane::Stack, false) => Pane::Watches,
                    (Pane::Watches, true) | (Pane::Locals, false) => Pane::Stack,
                    _ => Pane::Locals,
                };
                inspector.show(next);
            }
            Insert => return self.action(AddWatch),
            Delete => inspector.remove_watch(),
            F(2) if key.modifiers == KeyModifiers::NONE => {
                if inspector.pane == Pane::Watches
                    && inspector.path().is_none()
                    && let Some(w) = inspector.watches.get(inspector.row)
                {
                    self.mode = Mode::Prompt(EditWatch, w.name.clone());
                }
            }
            Left | Backspace => inspector.back(),
            Right | Enter => {
                let row = inspector.row;
                if inspector.pane == Pane::Stack {
                    if let Some(session) = &mut self.debug.session
                        && let Some(frame) = inspector.frames.get(row)
                    {
                        let source = frame.source.clone();
                        inspector.select(&mut session.client, row)?;
                        inspector.show(Pane::Locals);
                        self.mode = Mode::Edit;
                        if let Some(location) = source {
                            self.goto_debug_line(&location)?;
                        }
                    }
                } else if let Some(var) = inspector.values().get(row) {
                    if var.expandable() {
                        if let Some(session) = &mut self.debug.session {
                            inspector.expand(&mut session.client)?;
                        }
                    } else if inspector.pane == Pane::Watches
                        && inspector.path().is_none()
                        && var.value.is_empty()
                    {
                        self.mode = Mode::Prompt(EditWatch, var.name.clone());
                    } else {
                        self.mode = Mode::Info(
                            "Value".into(),
                            format!("{}  {}\n\n{}", var.name, var.ty, var.value),
                            0,
                        );
                    }
                } else if inspector.pane == Pane::Watches {
                    return self.action(AddWatch);
                }
            }
            _ => {
                if let Some(action) = menu::shortcut(key, false) {
                    return self.action(action);
                }
                inspector.row = navigate(key, inspector.row, inspector.count().max(1));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_invalidates_and_reindexes_inflight_requests() {
        let mut data = Inspector::default();
        data.show(Pane::Watches);
        data.watches = vec![Variable::watch("a".into()), Variable::watch("b".into())];
        data.pending.insert(11, Query::Watch(0));
        data.pending.insert(12, Query::Watch(1));
        data.remove_watch();
        assert_eq!(data.watches[0].name, "b");
        assert!(!data.pending.contains_key(&11));
        assert!(matches!(data.pending.get(&12), Some(Query::Watch(0))));
        data.clear_stop();
        assert!(data.pending.is_empty());
    }

    #[test]
    fn desktop_only_restores_watch_expressions() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut app = App::new(root)?;
        app.state_dir = Some(temp.path().to_owned());
        let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
        for key in [Esc, Char('d'), Char('a')] {
            app.key(plain(key))?;
        }
        app.paste("total".into());
        app.key(plain(Enter))?;
        app.key(plain(F(2)))?;
        app.paste(" + 1".into());
        app.key(plain(Enter))?;
        let watch = &mut app.debug.inspect.watches[0];
        watch.value = "123".into();
        watch.reference = 42;
        app.save_desktop()?;
        let mut reopened = App::new(root)?;
        reopened.state_dir = app.state_dir;
        reopened.restore_desktop(None);
        let watch = &reopened.debug.inspect.watches[0];
        assert_eq!(watch.name, "total + 1");
        assert!(watch.value.is_empty() && !watch.expandable());
        reopened.action(Watches)?;
        reopened.key(plain(Delete))?;
        assert!(reopened.debug.inspect.watches.is_empty());
        Ok(())
    }
}
