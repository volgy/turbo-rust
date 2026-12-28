// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::syntax::Syntax;
use std::{
    cell::OnceCell,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use ratatui_textarea::{CursorMove, TextArea};
use tempfile::NamedTempFile;

pub struct Editor {
    pub path: PathBuf,
    pub text: TextArea<'static>,
    pub dirty: bool,
    pub bounds: Option<ratatui::layout::Rect>,
    pub layer: usize,
    syntax: OnceCell<Syntax>,
    saved: Option<String>,
    newline: &'static str,
}

impl Editor {
    pub fn open(path: &Path) -> io::Result<Self> {
        let path = path.canonicalize()?;
        if !path.is_file() {
            return Err(io::Error::other("Choose a regular file"));
        }
        let source = fs::read_to_string(&path)?;
        if source.contains('\0') {
            return Err(io::Error::other("Can't edit a binary file"));
        }
        Ok(Self::new(path, Some(source)))
    }

    pub fn new(path: PathBuf, saved: Option<String>) -> Self {
        let source = saved.as_deref().unwrap_or("");
        let newline = if source.contains("\r\n") && source.split("\r\n").all(|s| !s.contains('\n'))
        {
            "\r\n"
        } else {
            "\n"
        };
        // Keep the final empty line so a save preserves the presence of a trailing newline.
        let mut text = TextArea::from(source.split(newline));
        text.set_tab_length(4);
        text.set_max_histories(1000);
        Self {
            path,
            text,
            dirty: saved.is_none(),
            bounds: None,
            layer: 0,
            syntax: OnceCell::new(),
            saved,
            newline,
        }
    }

    pub fn syntax(&self) -> &Syntax {
        self.syntax
            .get_or_init(|| Syntax::new(self.text.lines(), self.text.tab_length()))
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut TextArea<'static>) -> bool) {
        if change(&mut self.text) {
            self.dirty = true;
            self.syntax.take();
        }
    }

    pub fn bracket_pair(&self) -> Option<((usize, usize), (usize, usize))> {
        let pos = self.text.cursor();
        self.syntax().pair((pos.0, pos.1))
    }

    pub fn match_bracket(&mut self) -> io::Result<()> {
        let Some((_, (row, col))) = self.bracket_pair() else {
            return Err(io::Error::other("No matching bracket at the cursor"));
        };
        let coord = |n| u16::try_from(n).unwrap_or(u16::MAX);
        self.text.cancel_selection();
        self.text
            .move_cursor(CursorMove::Jump(coord(row), coord(col)));
        Ok(())
    }

    pub fn file_at_cursor(&self) -> io::Result<PathBuf> {
        use regex::Regex;
        use std::sync::LazyLock;
        static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"\n]+)""#).unwrap());
        static MODULE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\bmod\s+(?:r#)?([\p{XID_Start}_]\p{XID_Continue}*)\s*;").unwrap()
        });
        let pos = self.text.cursor();
        let line = &self.text.lines()[pos.0];
        let byte = line
            .char_indices()
            .nth(pos.1)
            .map_or(line.len(), |(i, _)| i);
        let parent = self.path.parent().unwrap();
        for caps in QUOTED.captures_iter(line) {
            if caps.get(0).unwrap().range().contains(&byte) {
                return Ok(parent.join(&caps[1]));
            }
        }
        for caps in MODULE.captures_iter(line) {
            if caps.get(0).unwrap().range().contains(&byte) {
                let stem = self.path.file_stem().unwrap_or_default();
                let nested = parent.join(stem);
                let dirs = if matches!(stem.to_str(), Some("main" | "lib" | "mod")) {
                    [parent, nested.as_path()]
                } else {
                    [nested.as_path(), parent]
                };
                for dir in dirs {
                    let path = dir.join(&caps[1]);
                    for file in [path.with_extension("rs"), path.join("mod.rs")] {
                        if file.is_file() {
                            return Ok(file);
                        }
                    }
                }
            }
        }
        Err(io::Error::other(
            "Place the cursor on a quoted path or a mod declaration",
        ))
    }

    pub fn newline(&mut self) {
        let pos = self.text.cursor();
        let line = &self.text.lines()[pos.0];
        let prefix: String = line.chars().take(pos.1).collect();
        let indent = &prefix[..prefix.len() - prefix.trim_start().len()];
        let (opens, split) = if self.path.extension().is_some_and(|s| s == "rs") {
            self.syntax().indentation(pos.0, &prefix)
        } else {
            (prefix.trim_end().ends_with('{'), false)
        };
        let mut insert = format!("\n{indent}");
        if opens {
            insert.push_str(if indent.ends_with('\t') { "\t" } else { "    " });
        }
        if split {
            insert.push('\n');
            insert.push_str(indent);
        }
        self.edit(|text| text.insert_str(insert));
        if split {
            self.text.move_cursor(CursorMove::Up);
            self.text.move_cursor(CursorMove::End);
        }
    }

    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let contents = self.text.lines().join(self.newline);
        let mut tmp = NamedTempFile::new_in(self.path.parent().unwrap())?;
        tmp.write_all(contents.as_bytes())?;
        if let Some(original) = &self.saved {
            if fs::read_to_string(&self.path)? != *original || self.path.is_symlink() {
                return Err(io::Error::other(format!(
                    "Changed on disk: {}",
                    self.path.display()
                )));
            }
            tmp.as_file()
                .set_permissions(fs::metadata(&self.path)?.permissions())?;
            tmp.persist(&self.path)?;
        } else {
            tmp.persist_noclobber(&self.path)?;
        }
        self.saved = Some(contents);
        self.dirty = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(source: &str) -> Editor {
        let mut w = Editor::new("demo.rs".into(), Some(source.into()));
        w.text.move_cursor(CursorMove::End);
        w
    }

    #[test]
    fn open_at_cursor_handles_nested_modules_and_quoted_paths() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(root.join("math/vector"))?;
        fs::write(root.join("math/vector/mod.rs"), "")?;
        let mut w = Editor::new(
            root.join("math.rs"),
            Some("pub mod vector;\nlet π = include_str!(\"a file.txt\");".into()),
        );
        w.text.move_cursor(CursorMove::Jump(0, 9));
        assert_eq!(w.file_at_cursor()?, root.join("math/vector/mod.rs"));
        w.text.move_cursor(CursorMove::Jump(1, 25));
        assert_eq!(w.file_at_cursor()?, root.join("a file.txt"));
        w.text.move_cursor(CursorMove::Jump(1, 0));
        assert!(w.file_at_cursor().is_err());
        Ok(())
    }

    #[test]
    fn enter_splits_empty_pairs_as_one_edit() {
        for (start, end) in [
            ("    if ready {", "}"),
            ("    call(", ")"),
            ("    let a = [", "]"),
        ] {
            let original = format!("{start}{end}");
            let mut w = editor(&original);
            w.text.move_cursor(CursorMove::Back);
            w.newline();
            assert_eq!(w.text.lines(), [start, "        ", &format!("    {end}")]);
            assert_eq!(w.text.cursor(), (1, 8));
            w.edit(|text| text.undo());
            assert_eq!(w.text.lines(), [original]);
        }
    }

    #[test]
    fn indentation_respects_tabs_comments_and_raw_strings() {
        for (start, indent) in [
            ("\tfn f() {", "\t\t"),
            ("    // {", "    "),
            ("  let s = r#\"{", "  "),
            ("  /* [", "  "),
            ("  }", "  "),
        ] {
            let mut w = editor(start);
            w.newline();
            assert_eq!(w.text.lines()[1], indent);
        }
    }

    #[test]
    fn matching_updates_after_edits_and_undo() {
        let mut w = editor("fn f() {\n    /* } */\n}");
        w.match_bracket().unwrap();
        assert_eq!(w.text.cursor(), (2, 0));
        assert!(!w.dirty);
        w.edit(|text| text.insert_str("//"));
        assert_eq!(w.bracket_pair(), None);
        w.edit(|text| text.undo());
        w.match_bracket().unwrap();
        assert_eq!(w.text.cursor(), (0, 7));
    }
}
