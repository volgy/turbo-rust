// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use ratatui_textarea::TextArea;
use tempfile::NamedTempFile;

pub struct Editor {
    pub path: PathBuf,
    pub text: TextArea<'static>,
    pub dirty: bool,
    pub bounds: Option<ratatui::layout::Rect>,
    pub layer: usize,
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
            saved,
            newline,
        }
    }

    pub fn newline(&mut self) {
        let pos = self.text.cursor();
        let line = &self.text.lines()[pos.0];
        let prefix: String = line.chars().take(pos.1).collect();
        let indent = &prefix[..prefix.len() - prefix.trim_start().len()];
        let extra = if prefix.trim_end().ends_with('{') {
            "    "
        } else {
            ""
        };
        self.dirty |= self.text.insert_str(format!("\n{indent}{extra}"));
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
