// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use ratatui::crossterm::event::{KeyCode, KeyCode::*, KeyEvent, KeyModifiers as Mod};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    New,
    NewProject,
    OpenProject,
    RecentProjects,
    Reopen(usize),
    Open,
    Save,
    Quit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Find,
    Again,
    GoLine,
    OpenAtCursor,
    LocalMenu,
    About,
    Definition,
    References,
    Back,
    MatchBracket,
    PrevError,
    NextError,
    Run,
    Test,
    Check,
    Make,
    DebugRun,
    Breakpoint,
    StepInto,
    StepOver,
    StepOut,
    RunTo,
    Reset,
    DebugLog,
    AddWatch,
    EditWatch,
    Watches,
    Locals,
    CallStack,
    Targets,
    Manifest,
    Release,
    UserScreen,
    Zoom,
    Tile,
    Cascade,
    MoveSize,
    Next,
    Close,
    Log,
    Help,
    HelpIndex,
    Keys,
    InspectKey,
    License,
    OpenMenu(usize),
    Window(usize),
}
use Action::*;

pub type Item = (Action, &'static str, &'static str, &'static str);
pub const LOCAL: &[(Action, &str)] = &[
    (Undo, "Undo"),
    (Cut, "Cu&t"),
    (Copy, "Copy"),
    (Paste, "Paste"),
    (OpenAtCursor, "Open file at cursor"),
    (GoLine, "Go to line number..."),
    (Breakpoint, "Breakpoint"),
    (Help, "Help"),
];

pub const MENUS: &[(&str, &[Item])] = &[
    (
        "File",
        &[
            (New, "New...", "", "Create a named file in this workspace"),
            (Open, "Open...", "F3", "Browse files and directories"),
            (
                NewProject,
                "New &project...",
                "",
                "Create a console, BGI, Crt or library project",
            ),
            (Save, "Save", "F2", "Write the active window to disk"),
            (Quit, "E&xit", "Alt+X", "Leave Turbo Rust"),
        ],
    ),
    (
        "Edit",
        &[
            (Undo, "Undo", "Alt+Bksp", "Undo the last change"),
            (Redo, "Redo", "Ctrl+Y", "Redo the last change"),
            (
                Cut,
                "Cu&t",
                "Shift+Del",
                "Cut selection to the IDE clipboard",
            ),
            (Copy, "Copy", "Ctrl+Ins", "Copy selected text"),
            (Paste, "Paste", "Shift+Ins", "Insert the IDE clipboard"),
            (
                LocalMenu,
                "Local menu",
                "Alt+F10",
                "Open the editor menu at the cursor",
            ),
        ],
    ),
    (
        "Search",
        &[
            (
                Find,
                "Find...",
                "Ctrl+F",
                "Find literal text in the active window",
            ),
            (Again, "Search &Again", "Ctrl+L", "Repeat the last search"),
            (
                GoLine,
                "Go to line number...",
                "",
                "Move to a line in this window",
            ),
            (
                OpenAtCursor,
                "Open at cursor",
                "Ctrl+Ent",
                "Open a quoted file or Rust module",
            ),
            (
                Definition,
                "Definition",
                "F12",
                "Go to the definition at the cursor",
            ),
            (
                References,
                "References...",
                "Shift+F12",
                "Find references to the symbol at the cursor",
            ),
            (
                Back,
                "Back",
                "Ctrl+F12",
                "Return to the previous source location",
            ),
            (
                MatchBracket,
                "Match bracket",
                "Ctrl+]",
                "Jump between paired brackets, braces or parentheses",
            ),
            (
                PrevError,
                "Previous error",
                "Alt+F7",
                "Jump to the previous diagnostic",
            ),
            (
                NextError,
                "Next error",
                "Alt+F8",
                "Jump to the next diagnostic",
            ),
        ],
    ),
    (
        "Run",
        &[
            (
                Run,
                "Run",
                "Ctrl+F9",
                "Save all and run the chosen binary or example",
            ),
            (Test, "Test", "", "Save all and test the selected package"),
        ],
    ),
    (
        "Compile",
        &[
            (
                Check,
                "Check",
                "Alt+F9",
                "Save all and check the target without linking",
            ),
            (
                Make,
                "Make",
                "F9",
                "Save all and build the current Cargo target",
            ),
        ],
    ),
    (
        "Debug",
        &[
            (
                DebugRun,
                "Run/Continue",
                "",
                "Debug the target or resume a paused program",
            ),
            (
                Breakpoint,
                "Breakpoint",
                "Ctrl+F8",
                "Toggle a breakpoint on the current line",
            ),
            (
                RunTo,
                "Run to &cursor",
                "F4",
                "Run to this line or the next breakpoint",
            ),
            (
                StepInto,
                "Trace into",
                "F7",
                "Enter a call or start at main",
            ),
            (
                StepOver,
                "Step over",
                "F8",
                "Step over calls or start at main",
            ),
            (
                StepOut,
                "Step o&ut",
                "Shift+F8",
                "Return to the calling function",
            ),
            (
                Reset,
                "R&eset",
                "Ctrl+F2",
                "Stop debugging and return to editing",
            ),
            (
                AddWatch,
                "Add watch...",
                "Ctrl+F7",
                "Watch an expression in the selected frame",
            ),
            (Watches, "Watches", "", "Browse, edit or remove watches"),
            (Locals, "Locals", "", "Inspect local variables and fields"),
            (
                CallStack,
                "Call stac&k",
                "Ctrl+F3",
                "Select a caller to inspect its variables",
            ),
            (
                DebugLog,
                "Output...",
                "",
                "Show the most recent program output",
            ),
        ],
    ),
    (
        "Project",
        &[
            (
                OpenProject,
                "Open project...",
                "",
                "Switch workspace by opening its Cargo.toml",
            ),
            (
                RecentProjects,
                "Recent projects...",
                "",
                "Reopen a saved desktop",
            ),
            (Targets, "Target...", "", "Choose the primary Cargo target"),
            (Manifest, "Manifest", "", "Open the workspace Cargo.toml"),
        ],
    ),
    (
        "Options",
        &[(Release, "Release", "", "Toggle the Cargo release profile")],
    ),
    (
        "Window",
        &[
            (
                UserScreen,
                "User screen",
                "Alt+F5",
                "Switch back to the terminal output",
            ),
            (Zoom, "Zoom", "F5", "Maximize or restore the active window"),
            (
                MoveSize,
                "Size/Move",
                "Ctrl+F5",
                "Arrows move, Shift+arrows resize, Enter accepts",
            ),
            (Tile, "Tile", "Shift+F5", "Arrange windows side by side"),
            (
                Cascade,
                "C&ascade",
                "",
                "Stack windows with their titles visible",
            ),
            (Next, "Next", "F6", "Activate the next editor window"),
            (Close, "Close", "Alt+F3", "Close the active editor"),
            (Log, "Messages...", "", "Read the last Check or Make output"),
        ],
    ),
    (
        "Help",
        &[
            (
                Help,
                "Topic lookup",
                "F1",
                "Look up the word under the cursor (also Ctrl+F1)",
            ),
            (
                HelpIndex,
                "Inde&x...",
                "Shift+F1",
                "Search the Rust, BGI and Crt reference",
            ),
            (Keys, "Keys...", "", "Show Turbo Rust keyboard help"),
            (About, "About...", "", "About Turbo Rust"),
            (
                InspectKey,
                "Inspect key...",
                "",
                "See what the terminal sends without running the command",
            ),
            (
                License,
                "License...",
                "",
                "Read the GPLv3 license and warranty notice",
            ),
        ],
    ),
];

// The renderer and both input paths must agree on the dynamic File menu.
pub fn items(
    menu: usize,
    closed: &[crate::desktop::Closed],
) -> Vec<(Action, String, &'static str, &'static str)> {
    let mut items: Vec<_> = MENUS[menu]
        .1
        .iter()
        .map(|&(a, label, key, hint)| (a, label.to_owned(), key, hint))
        .collect();
    if menu == 0 {
        for (i, c) in closed.iter().enumerate() {
            let name = c.path.file_name().unwrap_or_default().to_string_lossy();
            items.push((
                Reopen(i),
                format!("&{} {}", i + 1, name),
                "",
                "Reopen a recently closed file",
            ));
        }
    }
    items
}

// An ampersand marks a mnemonic when it isn't the first letter.
pub fn split_label(name: &str) -> (&str, &str) {
    name.split_once('&').unwrap_or(("", name))
}

pub fn mnemonic(name: &str) -> char {
    split_label(name).1.as_bytes()[0].to_ascii_lowercase() as char
}

// The bare menu bar doubles as an Alt prefix. Terminals may already
// combine a rapid Esc + letter into a single Alt event.
pub fn shortcut(key: KeyEvent, prefix: bool) -> Option<Action> {
    let code = match key.code {
        Char(c) if c.is_ascii_uppercase() => Char(c.to_ascii_lowercase()),
        code => code,
    };
    if prefix
        && (key.modifiers.is_empty() || (key.modifiers == Mod::SHIFT && matches!(code, Char(_))))
        && let Some(action) = binding(code, Mod::ALT)
    {
        return Some(action);
    }
    // Legacy xterm modifier 9 is decoded as Super by Crossterm on macOS.
    let modifiers = match (key.code, key.modifiers) {
        (_, Mod::META) => Mod::ALT,
        #[cfg(target_os = "macos")]
        (F(_), Mod::SUPER) => Mod::ALT,
        _ => key.modifiers,
    };
    binding(code, modifiers)
}

fn binding(code: KeyCode, modifiers: Mod) -> Option<Action> {
    Some(match (code, modifiers) {
        (F(1), Mod::NONE | Mod::CONTROL) => Help,
        (F(1), Mod::SHIFT) => HelpIndex,
        (F(10), Mod::ALT) => LocalMenu,
        (Enter, Mod::CONTROL) => OpenAtCursor,
        (F(12), Mod::NONE) => Definition,
        (F(12), Mod::SHIFT) => References,
        (F(12), Mod::CONTROL) => Back,
        (F(2), Mod::CONTROL) => Reset,
        (F(3), Mod::CONTROL) => CallStack,
        (F(7), Mod::CONTROL) => AddWatch,
        (F(4), Mod::NONE) => RunTo,
        (F(7), Mod::NONE) => StepInto,
        (F(8), Mod::NONE) => StepOver,
        (F(8), Mod::SHIFT) => StepOut,
        (F(8), Mod::CONTROL) => Breakpoint,
        (F(2), Mod::NONE) | (Char('s'), Mod::CONTROL) => Save,
        (F(3), Mod::ALT) => Close,
        (F(3), Mod::NONE) | (Char('o'), Mod::CONTROL) => Open,
        (F(5), Mod::CONTROL) => MoveSize,
        (F(5), Mod::SHIFT) => Tile,
        (F(5), Mod::ALT) => UserScreen,
        (F(5), Mod::NONE) => Zoom,
        (F(6), Mod::NONE) => Next,
        (F(7), Mod::ALT) => PrevError,
        (F(8), Mod::ALT) => NextError,
        (F(9), Mod::CONTROL) => Run,
        (F(9), Mod::ALT) => Check,
        (F(9), Mod::NONE) => Make,
        (Char('x'), Mod::ALT) | (Char('q'), Mod::CONTROL) => Quit,
        (Char(c @ '1'..='9'), Mod::ALT) => Window(c as usize - '1' as usize),
        (Char(c), Mod::ALT) => OpenMenu(
            MENUS
                .iter()
                .position(|m| mnemonic(m.0) == c.to_ascii_lowercase())?,
        ),
        (Backspace, Mod::ALT) | (Char('z'), Mod::CONTROL) => Undo,
        (Char('y'), Mod::CONTROL) => Redo,
        (Char('x'), Mod::CONTROL) | (Delete, Mod::SHIFT) => Cut,
        (Char('c'), Mod::CONTROL) | (Insert, Mod::CONTROL) => Copy,
        (Char('v'), Mod::CONTROL) => Paste,
        (Insert, Mod::SHIFT) => Paste,
        // Legacy terminals send 0x1d for Ctrl+], which Crossterm decodes as Ctrl+5.
        (Char(']' | '5'), Mod::CONTROL) => MatchBracket,
        (Char('f'), Mod::CONTROL) => Find,
        (Char('l'), Mod::CONTROL) => Again,
        _ => return None,
    })
}

// Describe shortcuts with the same menu labels used to invoke them.
pub fn describe(key: KeyEvent) -> String {
    match shortcut(key, false) {
        Some(OpenMenu(i)) => format!("{} menu", MENUS[i].0),
        Some(Window(i)) => format!("Window {}", i + 1),
        Some(action) => {
            for (menu, items) in MENUS {
                if let Some((_, label, ..)) = items.iter().find(|i| i.0 == action) {
                    return format!("{menu} > {}", label.replace('&', ""));
                }
            }
            unreachable!("Each command has a menu entry")
        }
        None if key.code == F(10) => "Menu bar".into(),
        None if matches!(key.code, Char(_)) && (key.modifiers - Mod::SHIFT).is_empty() => {
            "Text input".into()
        }
        None => "No menu shortcut".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_bracket_accepts_legacy_and_extended_keys() {
        for ch in [']', '5'] {
            assert_eq!(
                shortcut(KeyEvent::new(Char(ch), Mod::CONTROL), false),
                Some(MatchBracket)
            );
            assert_eq!(shortcut(KeyEvent::new(Char(ch), Mod::NONE), false), None);
        }
    }

    #[test]
    fn esc_prefix_covers_the_alt_shortcuts() {
        for (code, action) in [
            (Char('x'), Quit),
            (Char('1'), Window(0)),
            (Char('9'), Window(8)),
            (Backspace, Undo),
            (F(3), Close),
            (F(5), UserScreen),
            (F(7), PrevError),
            (F(8), NextError),
            (F(9), Check),
        ] {
            assert_eq!(shortcut(KeyEvent::new(code, Mod::NONE), true), Some(action));
            for modifier in [Mod::ALT, Mod::META] {
                assert_eq!(shortcut(KeyEvent::new(code, modifier), false), Some(action));
            }
        }
        for (i, (name, _)) in MENUS.iter().enumerate() {
            let key = KeyEvent::new(Char(mnemonic(name)), Mod::NONE);
            assert_eq!(shortcut(key, true), Some(OpenMenu(i)));
        }
        assert_eq!(shortcut(KeyEvent::new(F(9), Mod::NONE), false), Some(Make));
        assert_eq!(
            shortcut(KeyEvent::new(F(9), Mod::CONTROL), false),
            Some(Run)
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            shortcut(KeyEvent::new(F(9), Mod::SUPER), false),
            Some(Check)
        );
    }
}
