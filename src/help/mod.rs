// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! A small offline reference. Look up the spelling at the caret, without
//! starting a compiler or requiring a working Cargo project.
mod bgi;
mod crt;
mod rust;

use crate::{Editor, navigate};
use ratatui::crossterm::event::{KeyCode::*, KeyEvent, KeyModifiers as Mod};
use regex::Regex;
use std::sync::LazyLock;

pub struct Topic {
    words: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
    pub links: &'static [&'static str],
}

const fn topic(
    words: &'static str,
    summary: &'static str,
    example: &'static str,
    links: &'static [&'static str],
) -> Topic {
    Topic {
        words,
        summary,
        example,
        links,
    }
}

pub struct Entry {
    pub name: &'static str,
    pub section: &'static str,
    pub topic: &'static Topic,
}

static INDEX: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    let mut entries = vec![];
    for (section, topics) in [
        ("Rust", rust::TOPICS),
        ("BGI", bgi::TOPICS),
        ("Crt", crt::TOPICS),
    ] {
        for t in topics {
            for name in t.words.split_ascii_whitespace() {
                entries.push(Entry {
                    name,
                    section,
                    topic: t,
                });
            }
        }
    }
    entries.sort_by_cached_key(|e| e.name.to_ascii_lowercase());
    entries
});

fn lookup(word: &str) -> Option<&'static Entry> {
    INDEX.iter().find(|e| e.name == word)
}

fn symbol(line: &str, column: usize) -> Option<&str> {
    static TOKEN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[\p{XID_Start}_]\p{XID_Continue}*!?|\?").unwrap());
    // TextArea columns count characters. Regex offsets count UTF-8 bytes.
    let byte = line
        .char_indices()
        .nth(column)
        .map_or(line.len(), |(i, _)| i);
    let mut previous = None;
    for m in TOKEN.find_iter(line) {
        let word = if line[m.end()..].starts_with('=') {
            m.as_str().strip_suffix('!').unwrap_or(m.as_str())
        } else {
            m.as_str()
        };
        if m.range().contains(&byte) {
            return Some(word);
        }
        if m.end() == byte {
            previous = Some(word);
        }
        if m.start() > byte {
            break;
        }
    }
    previous
}

pub struct Search {
    pub query: String,
    pub missing: Option<String>,
    pub selected: usize,
    pub results: Vec<&'static Entry>,
}

impl Search {
    fn new(missing: Option<&str>) -> Self {
        Self {
            query: String::new(),
            missing: missing.map(str::to_owned),
            selected: 0,
            results: INDEX.iter().collect(),
        }
    }

    fn filter(&mut self) {
        self.selected = 0;
        self.missing = None;
        let q = self.query.to_ascii_lowercase();
        self.results = INDEX
            .iter()
            .filter(|e| e.name.to_ascii_lowercase().contains(&q))
            .collect();
        self.results
            .sort_by_key(|e| !e.name.to_ascii_lowercase().starts_with(&q));
    }
}

pub enum Page {
    Index(Search),
    Topic {
        entry: &'static Entry,
        link: usize,
        scroll: u16,
        max_scroll: u16,
    },
}

impl Page {
    fn topic(entry: &'static Entry) -> Self {
        Self::Topic {
            entry,
            link: 0,
            scroll: 0,
            max_scroll: 0,
        }
    }
}

pub struct Help {
    pub page: Page,
    history: Vec<Page>,
}

impl Help {
    pub fn open(editor: Option<&Editor>) -> Self {
        let word = editor.and_then(|e| {
            let pos = e.text.cursor();
            symbol(&e.text.lines()[pos.0], pos.1)
        });
        let page = match word.and_then(lookup) {
            Some(entry) => Page::topic(entry),
            None => Page::Index(Search::new(word)),
        };
        Self {
            page,
            history: Vec::new(),
        }
    }

    fn visit(&mut self, page: Page) {
        self.history.push(std::mem::replace(&mut self.page, page));
    }

    pub fn follow(&mut self, i: usize) {
        let entry = match &mut self.page {
            Page::Index(s) => {
                s.selected = i;
                s.results.get(i).copied()
            }
            Page::Topic { entry, link, .. } => {
                *link = i;
                entry.topic.links.get(i).and_then(|word| lookup(word))
            }
        };
        if let Some(entry) = entry {
            self.visit(Page::topic(entry));
        }
    }

    pub fn paste(&mut self, input: &str) {
        if let Page::Index(s) = &mut self.page {
            s.query.push_str(input.lines().next().unwrap_or(""));
            s.filter();
        }
    }

    // Returning false dismisses the viewer without touching the editor.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        let has_query = matches!(&self.page, Page::Index(s) if !s.query.is_empty());
        match key.code {
            Esc => return false,
            Left => return self.back(),
            F(1) if key.modifiers.intersects(Mod::ALT | Mod::META | Mod::SUPER) => {
                return self.back();
            }
            Backspace if !has_query => return self.back(),
            F(1) | Char('/') => {
                if !matches!(self.page, Page::Index(_)) {
                    self.visit(Page::Index(Search::new(None)));
                }
            }
            Enter | Right => {
                let i = match &self.page {
                    Page::Topic { link, .. } => *link,
                    Page::Index(s) => s.selected,
                };
                self.follow(i);
            }
            _ => match &mut self.page {
                Page::Index(s) => match key.code {
                    Char(c) if (key.modifiers - Mod::SHIFT).is_empty() => {
                        s.query.push(c);
                        s.filter();
                    }
                    Backspace => {
                        s.query.pop();
                        s.filter();
                    }
                    _ => s.selected = navigate(key, s.selected, s.results.len().max(1)),
                },
                Page::Topic {
                    entry,
                    link,
                    scroll,
                    max_scroll,
                } => {
                    let n = entry.topic.links.len();
                    match key.code {
                        Tab => *link = (*link + 1) % n,
                        BackTab => *link = (*link + n - 1) % n,
                        _ => {
                            *scroll =
                                navigate(key, *scroll as usize, *max_scroll as usize + 1) as u16
                        }
                    }
                }
            },
        }
        true
    }

    fn back(&mut self) -> bool {
        if let Some(previous) = self.history.pop() {
            self.page = previous;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Mode};
    use std::{collections::HashSet, path::Path};

    fn key(code: ratatui::crossterm::event::KeyCode) -> KeyEvent {
        KeyEvent::new(code, Mod::NONE)
    }

    #[test]
    fn tokens_use_character_offsets_and_recognize_macros_and_question_mark() {
        assert_eq!(symbol("π.位置(); g.circle(0)", 12), Some("circle"));
        assert_eq!(symbol("std::println!(x)", 12), Some("println!"));
        assert_eq!(symbol("initgraph()?", 11), Some("?"));
        assert_eq!(symbol("i!=0", 0), Some("i"));
        assert_eq!(symbol("Vec", 3), Some("Vec"));
        assert_eq!(symbol("   ", 1), None);
    }

    #[test]
    fn all_reference_links_resolve_and_fit_the_smallest_viewer() {
        let mut words = HashSet::new();
        for entry in INDEX.iter() {
            assert!(words.insert(entry.name), "duplicate {}", entry.name);
            assert!(!entry.topic.links.is_empty());
            let mut width = 0;
            for name in entry.topic.links {
                assert!(lookup(name).is_some(), "missing {name}");
                width += name.len() + 2;
            }
            assert!(width <= 34, "links overflow on {}", entry.name);
        }
    }

    #[test]
    fn unknown_identifier_opens_search_and_back_restores_the_query() {
        let editor = Editor::new("demo.rs".into(), Some("my_custom_fn".into()));
        let mut h = Help::open(Some(&editor));
        assert!(matches!(&h.page, Page::Index(s) if s.missing.as_deref() == Some("my_custom_fn")));
        h.paste("CIRc\nignored");
        h.key(key(Char('z')));
        h.key(key(Down));
        h.key(key(Enter));
        assert!(matches!(&h.page, Page::Index(s) if s.results.is_empty()));
        h.key(key(Backspace));
        h.key(key(Enter));
        assert!(matches!(&h.page, Page::Topic{entry,..} if entry.name=="circle"));
        h.key(key(Tab));
        h.key(key(Enter));
        assert!(matches!(&h.page, Page::Topic{entry,..} if entry.name=="fillellipse"));
        h.key(KeyEvent::new(F(1), Mod::ALT));
        assert!(matches!(h.page, Page::Topic { link: 1, .. }));
        h.key(key(Left));
        assert!(matches!(&h.page, Page::Index(s) if s.query=="CIRc" && s.results.len()==1));
        assert!(!h.key(key(Esc)));
    }

    #[test]
    fn shortcuts_and_menu_preserve_the_active_buffer() -> std::io::Result<()> {
        let mut app = App::new(Path::new(env!("CARGO_MANIFEST_DIR")))?;
        app.windows[0].text = ratatui_textarea::TextArea::from(["println!(\"Hello!\");"]);
        app.key(key(Right))?;
        for sequence in [
            vec![key(F(1))],
            vec![KeyEvent::new(F(1), Mod::CONTROL)],
            vec![key(Esc), key(Char('h')), key(Char('t'))],
        ] {
            for k in sequence {
                app.key(k)?;
            }
            assert!(
                matches!(&app.mode,Mode::Help(h) if matches!(h.page, Page::Topic {entry,..} if entry.name == "println!"))
            );
            app.key(key(Esc))?;
        }
        for k in [key(Esc), key(Char('h')), key(Char('x'))] {
            app.key(k)?;
        }
        assert!(matches!(&app.mode,Mode::Help(h) if matches!(h.page, Page::Index(_))));
        app.key(key(Esc))?;
        assert_eq!(app.windows[0].text.cursor(), (0, 1));
        assert!(!app.windows[0].dirty);
        assert!(!app.quit);
        Ok(())
    }
}
