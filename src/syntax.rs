// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! Lex the source buffer, including text above and to the left of the viewport.
//! Cursor positions count characters. Paint ranges count terminal cells.
use ratatui::text::Span;
use rustc_lexer::{FrontmatterAllowed, LiteralKind, TokenKind::*, tokenize};
use std::{collections::BTreeMap, ops::Range};

type Pos = (usize, usize);

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Style {
    Keyword,
    Comment,
    String,
    Number,
    Bracket(usize),
}

pub struct Syntax {
    pub rows: Vec<Vec<(Range<usize>, Style)>>,
    brackets: BTreeMap<Pos, Option<Pos>>,
}

fn keyword(word: &str) -> bool {
    matches!(
        word,
        "as" | "async"
            | "await"
            | "break"
            | "const"
            | "continue"
            | "crate"
            | "dyn"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
    )
}

pub(crate) fn advance(mut x: usize, part: &str, tab: usize) -> usize {
    for (i, piece) in part.split('\t').enumerate() {
        if i > 0 {
            x += tab - x % tab;
        }
        x += if piece.is_ascii() {
            piece.len()
        } else {
            Span::raw(piece).width()
        };
    }
    x
}

impl Syntax {
    pub fn new(lines: &[String], tab: u8) -> Self {
        let source = lines.join("\n");
        let mut rows = vec![vec![]; lines.len()];
        let mut brackets = BTreeMap::new();
        let mut stack = vec![];
        let (mut offset, mut row, mut col, mut x) = (0, 0, 0, 0);
        for token in tokenize(&source, FrontmatterAllowed::No) {
            let end = offset + token.len as usize;
            let text = &source[offset..end];
            offset = end;
            let style = match token.kind {
                LineComment { .. } | BlockComment { .. } => Some(Style::Comment),
                Literal {
                    kind: LiteralKind::Int { .. } | LiteralKind::Float { .. },
                    ..
                } => Some(Style::Number),
                Literal { .. } => Some(Style::String),
                Ident if keyword(text) => Some(Style::Keyword),
                OpenBracket | OpenBrace | OpenParen => {
                    let close = match text {
                        "(" => ")",
                        "[" => "]",
                        _ => "}",
                    };
                    stack.push((close, (row, col)));
                    brackets.insert((row, col), None);
                    Some(Style::Bracket(col))
                }
                CloseBracket | CloseBrace | CloseParen => {
                    if let Some((expected, open)) = stack.pop() {
                        if text == expected {
                            brackets.insert(open, Some((row, col)));
                            brackets.insert((row, col), Some(open));
                        } else {
                            // Do not pair across a syntax error.
                            stack.clear();
                        }
                    }
                    Some(Style::Bracket(col))
                }
                _ => None,
            };
            for (i, part) in text.split('\n').enumerate() {
                if i > 0 {
                    row += 1;
                    col = 0;
                    x = 0;
                }
                let next = advance(x, part, tab.max(1) as usize);
                if let Some(style) = style
                    && x < next
                {
                    rows[row].push((x..next, style));
                }
                x = next;
                col += part.chars().count();
            }
        }
        Self { rows, brackets }
    }

    /// Returns whether Enter should add a level and split off a closing delimiter.
    pub fn indentation(&self, row: usize, prefix: &str) -> (bool, bool) {
        let Some(col) = prefix.trim_end().chars().count().checked_sub(1) else {
            return (false, false);
        };
        let open = (row, col);
        match self.brackets.get(&open) {
            Some(None) => (true, false),
            Some(Some(close)) if *close > open => (true, *close == (row, prefix.chars().count())),
            _ => (false, false),
        }
    }

    pub fn pair(&self, (row, col): Pos) -> Option<(Pos, Pos)> {
        for pos in [(row, col), (row, col.saturating_sub(1))] {
            if let Some(Some(other)) = self.brackets.get(&pos) {
                return Some((pos, *other));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiline_tokens_ignore_brackets_and_keywords() {
        let s = Syntax::new(
            &[
                "fn f() { /* } /* */".into(),
                "\tfn */ let x = r#\"(\"".into(),
                "if }\"#; let n = 0xff_u8;".into(),
                "    let ch = '}'; // }".into(),
                "}".into(),
            ],
            4,
        );
        assert_eq!(s.pair((0, 7)), Some(((0, 7), (4, 0))));
        assert_eq!(s.pair((4, 1)), Some(((4, 0), (0, 7))));
        assert_eq!(s.pair((1, 19)), None);
        assert_eq!(s.rows[1][0], (0..9, Style::Comment));
        assert_eq!(s.rows[2][0], (0..6, Style::String));
        assert!(s.rows[2].contains(&(16..23, Style::Number)));
    }

    #[test]
    fn character_offsets_and_screen_cells_are_distinct() {
        let s = Syntax::new(&["\t界([1])".into()], 4);
        assert_eq!(s.rows[0][0], (6..7, Style::Bracket(2)));
        assert_eq!(s.pair((0, 2)), Some(((0, 2), (0, 6))));
        assert_eq!(s.pair((0, 3)), Some(((0, 3), (0, 5))));
        assert_eq!(s.pair((0, 7)), Some(((0, 6), (0, 2))));
    }
}
