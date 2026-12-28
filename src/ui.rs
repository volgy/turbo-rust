// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    App, Browser, Mode,
    create::TEMPLATES,
    debug::inspect::Pane,
    menu::{Action, MENUS},
    mouse::{Hit, Mouse, ScrollBar},
};
use ratatui::{
    crossterm::event::KeyCode,
    prelude::*,
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};

const BLUE: Color = Color::Rgb(0, 0, 170);
const TEAL: Color = Color::Rgb(0, 170, 170);
const CYAN: Color = Color::Rgb(85, 255, 255);
const GOLD: Color = Color::Rgb(255, 255, 85);
const SILVER: Color = Color::Rgb(195, 195, 195);
const RED: Color = Color::Rgb(170, 0, 0);
const BLACK: Color = Color::Black;
const WHITE: Color = Color::White;

pub const HELP: &str = "F10 or Esc    Menu bar. Use arrows and Enter, or type
              the red letters. Esc cancels a dialog.
Esc then key  Same as Alt+key in the editor
F1            Topic at cursor   Shift+F1 Index
Esc H T/X     Topic / Index     Esc H I  Inspect key
In help       Tab then Enter    Left  Back   Esc  Close
Esc F P       New project       Esc P O  Open project
Esc P R       Recent projects   Esc P M  Manifest
Esc W T/A     Tile / Cascade    Esc W S  Size/Move
Drag title to move, lower-right corner to resize.
Alt+F10       Local menu        Right-click or Esc E L
Esc S G       Go to line        Esc S O  Open at cursor
F2   Save     F3   Open     F5   Zoom     F6   Next
Alt+1..9      Switch window     Alt+F5  User screen
Alt+F3        Close window      Alt+X / Ctrl+Q  Exit

Shift+arrows  Select text       Ctrl+A  Select all
Ctrl+X/C/V    Cut, copy, paste (IDE clipboard)
Ctrl+Z/Y      Undo, redo        Ctrl+F  Find
Ctrl+L        Search again      Esc P T  Choose target
F12           Definition        Esc S D
Shift+F12     References        Esc S R
Ctrl+F12      Back              Esc S B
Ctrl+]        Match bracket     Esc S M

Alt+F9        Check             F9      Make
Ctrl+F9       Run / Continue    Esc R T  Test package
Esc D R       Debug / Continue  Ctrl+F2  Reset
Ctrl+F8       Breakpoint        F4       Run to cursor
F7 / F8       Into / Over       Shift+F8 Step out
Click the left border to toggle a breakpoint.
Esc D O       Debug output      Esc D E  Reset
Ctrl+F7       Add watch         Ctrl+F3  Call stack
Esc D L/W     Locals / Watches  Tab      Next pane
Enter         Inspect           Left     Back
Ins / F2 / Del   Add / Edit / Delete watch
Alt+F7/F8     Previous / next compiler diagnostic
Esc W M       Full build log    Esc R R  Run

Cargo commands save all windows. The target stays
selected when you switch files. Run trusted code only.";

fn colors(fg: Color, bg: Color) -> Style {
    Style::new().fg(fg).bg(bg)
}
fn bar() -> Style {
    colors(BLACK, SILVER)
}
fn hot(name: &str) -> Vec<Span<'_>> {
    let (prefix, rest) = crate::menu::split_label(name);
    vec![prefix.into(), rest[..1].fg(RED), rest[1..].into()]
}
fn row(r: Rect, y: u16) -> Rect {
    Rect::new(r.x, y, r.width, 1)
}
fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width - 2);
    let h = h.min(area.height - 2);
    Rect::new((area.width - w) / 2, (area.height - h) / 2, w, h)
}
fn panel(f: &mut Frame, mouse: &mut Mouse, r: Rect, title: &str) -> Rect {
    mouse.register(r, Hit::Panel);
    let shadow = Rect::new(r.x + 2, r.y + 1, r.width, r.height).intersection(f.area());
    f.render_widget(Block::new().bg(BLACK), shadow);
    f.render_widget(Clear, r);
    f.render_widget(
        Block::bordered()
            .border_type(BorderType::Double)
            .style(bar())
            .title(Line::from(format!(" {title} ")).centered()),
        r,
    );
    if !title.is_empty() {
        let close = Rect::new(r.x + 2, r.y, 3, 1);
        f.render_widget(Paragraph::new("[■]").style(bar()), close);
        mouse.register(close, Hit::Key(KeyCode::Esc));
    }
    r.inner(Margin::new(2, 1))
}

fn buttons(
    mouse: &mut Mouse,
    area: Rect,
    items: &[(&'static str, &'static str, Hit)],
) -> Line<'static> {
    let mut spans = Vec::new();
    let mut x = area.x;
    for &(key, label, hit) in items {
        let key = key.fg(RED);
        let width = (key.width() + label.trim_end().len()) as u16;
        if x + width <= area.right() {
            mouse.register(Rect::new(x, area.y, width, 1), hit);
        }
        x += (key.width() + label.len()) as u16;
        spans.extend([key, label.into()]);
    }
    Line::from(spans)
}

fn dialog_button(
    f: &mut Frame,
    mouse: &mut Mouse,
    x: u16,
    y: u16,
    label: &str,
    key: KeyCode,
    default: bool,
) {
    let r = Rect::new(x, y, 10, 1);
    mouse.register(r, Hit::Key(key));
    let shadow = Rect::new(x + 1, y + 1, 10, 1);
    f.render_widget(Paragraph::new("▀▀▀▀▀▀▀▀▀▀").style(bar()), shadow);
    let style = if default {
        colors(WHITE, Color::Rgb(0, 128, 0))
    } else {
        colors(BLACK, TEAL)
    };
    f.render_widget(Paragraph::new(label).centered().style(style), r);
}

pub fn draw(f: &mut Frame, app: &mut App, mouse: &mut Mouse) {
    mouse.clear();
    let area = f.area();
    if area.width < 40 || area.height < 12 {
        f.render_widget(Paragraph::new("Turbo Rust needs 40 x 12 or larger"), area);
        return;
    }
    let mut top = vec![" ≡ ".into()];
    let mut menu_x = 3;
    mouse.register(Rect::new(0, 0, 3, 1), Hit::Key(KeyCode::Esc));
    for (n, (name, _)) in MENUS.iter().enumerate() {
        let active = matches!(app.mode,Mode::Menu(i, _) if i == n);
        let x = top.iter().map(Span::width).sum::<usize>() as u16;
        mouse.register(
            Rect::new(x, 0, name.len() as u16 + 2, 1),
            Hit::Command(Action::OpenMenu(n)),
        );
        if active {
            menu_x = x;
        }
        let mut label = vec![" ".into()];
        label.extend(hot(name));
        label.push(" ".into());
        for s in label {
            top.push(if active { s.bg(TEAL) } else { s });
        }
    }
    f.render_widget(Paragraph::new(Line::from(top)).style(bar()), row(area, 0));
    let inspecting = app.debug.paused() || matches!(app.mode, Mode::DebugPane);
    let panel_height = if inspecting {
        (area.height / 3).clamp(5, 10)
    } else {
        5
    };
    let mh = if app.zoom { 0 } else { panel_height };
    app.area = Rect::new(0, 1, area.width, area.height - 2 - panel_height);
    let editor = Rect::new(0, 1, area.width, area.height - 2 - mh);
    let footer = row(area, area.height - 1);
    let mut status = Line::default();
    let editing = matches!(app.mode, Mode::Edit);
    if editing && app.debug.active() && area.width < 70 {
        status = buttons(
            mouse,
            footer,
            &[
                (" F7", " In ", Hit::Command(Action::StepInto)),
                (" F8", " Over ", Hit::Command(Action::StepOver)),
                (" ^F9", " Go ", Hit::Command(Action::DebugRun)),
                (" ^F2", " Reset", Hit::Command(Action::Reset)),
            ],
        );
    } else if editing && app.debug.active() {
        status = buttons(
            mouse,
            footer,
            &[
                (" F7", " Into ", Hit::Command(Action::StepInto)),
                (" F8", " Over ", Hit::Command(Action::StepOver)),
                (" ^F9", " Go ", Hit::Command(Action::DebugRun)),
                (" ^F2", " Reset ", Hit::Command(Action::Reset)),
                (" F4", " To cursor ", Hit::Command(Action::RunTo)),
                (" ^F8", " Break ", Hit::Command(Action::Breakpoint)),
                (" Esc", " Menu", Hit::Key(KeyCode::Esc)),
            ],
        );
    } else if editing {
        status = buttons(
            mouse,
            footer,
            &[
                (" F1", " Help ", Hit::Command(Action::Help)),
                (" F2", " Save ", Hit::Command(Action::Save)),
                (" F3", " Open ", Hit::Command(Action::Open)),
                (" F6", " Next ", Hit::Command(Action::Next)),
                (" F9", " Make ", Hit::Command(Action::Make)),
                (" ^F9", " Run ", Hit::Command(Action::Run)),
                (" Esc", " Menu ", Hit::Key(KeyCode::Esc)),
                (" Alt+X", " Exit", Hit::Command(Action::Quit)),
            ],
        );
    }
    draw_windows(f, app, mouse, editor);

    if !app.zoom && inspecting {
        let rect = Rect::new(0, editor.bottom(), area.width, mh);
        draw_inspector(f, app, mouse, rect);
    } else if !app.zoom {
        let messages = Rect::new(0, editor.bottom(), area.width, mh);
        if editing {
            mouse.register(
                messages,
                Hit::Command(if app.debug.active() {
                    Action::DebugLog
                } else {
                    Action::Log
                }),
            );
            if !app.debug.active() && !app.report.issues.is_empty() {
                mouse.register(row(messages, messages.y + 2), Hit::Diagnostic);
            }
        }
        let profile = if app.debug.active() {
            "debug"
        } else if app.project.release {
            "release"
        } else {
            "dev"
        };
        let label = app
            .project
            .target()
            .map_or("Project > Target...".into(), |t| t.label());
        let report = &app.report;
        let mut lines = vec![Line::from(vec![
            format!(" {}  ", report.status).fg(WHITE),
            format!(" {label}  [{profile}]").fg(GOLD),
        ])];
        if app.debug.active() {
            let detail = if let Some(at) = &app.debug.location {
                let path = at.path.strip_prefix(&app.project.root).unwrap_or(&at.path);
                format!(" {}:{}", path.display(), at.line)
            } else if app.debug.paused() {
                " Source unavailable".into()
            } else {
                " Ctrl+F2  Reset    Esc D O  Output".into()
            };
            lines.push(Line::from(detail).fg(GOLD));
            let output = app
                .debug
                .output
                .lines()
                .next_back()
                .unwrap_or("Read-only while debugging. Click here for output.");
            lines.push(Line::from(format!(" {output}")));
        } else if let Some(issue) = report.issues.get(report.index) {
            lines.push(
                Line::from(format!(
                    " {}/{}  {}",
                    report.index + 1,
                    report.issues.len(),
                    issue.summary
                ))
                .fg(if issue.error { Color::LightRed } else { GOLD }),
            );
            let hint = issue
                .detail
                .lines()
                .find(|l| l.contains("help:") || l.contains("^^"))
                .unwrap_or("Alt+F7/F8  Cycle diagnostics   Window > Messages  Full log");
            lines.push(Line::from(format!(" {}", hint.trim())));
        } else {
            lines.push(Line::from(format!(" {}", app.project.root.display())));
            let hints = [
                (
                    " Esc P T",
                    "  Choose target  ",
                    Hit::Command(Action::Targets),
                ),
                ("  Esc R R", "  Run  ", Hit::Command(Action::Run)),
                ("  Esc W M", "  Build log", Hit::Command(Action::Log)),
            ];
            let mut x = messages.x + 1;
            let mut line = Line::default();
            for (key, label, hit) in hints {
                let width = (key.len() + label.len()) as u16;
                if editing && x + width < messages.right() {
                    mouse.register(Rect::new(x, messages.y + 3, width, 1), hit);
                }
                line.push_span(key.fg(WHITE));
                line.push_span(label);
                x += width;
            }
            lines.push(line);
        }
        f.render_widget(
            Paragraph::new(lines).style(colors(CYAN, BLUE)).block(
                Block::bordered()
                    .title(if app.debug.active() {
                        " Debug "
                    } else {
                        " Messages "
                    })
                    .title_alignment(Alignment::Center),
            ),
            messages,
        );
    }

    // Modal dialogs obscure all editor and menu hit regions.
    if !matches!(app.mode, Mode::Edit | Mode::Menu(..) | Mode::DebugPane) {
        mouse.clear();
        mouse.register(footer, Hit::Panel);
    }
    match &mut app.mode {
        Mode::Edit | Mode::Screen => {}
        Mode::DebugPane => {
            use KeyCode::*;
            let short = area.width < 64;
            let mut items = vec![
                (" Esc", if short { " " } else { " Code " }, Hit::Key(Esc)),
                (" Tab", if short { " " } else { " Pane " }, Hit::Key(Tab)),
            ];
            if app.debug.inspect.path().is_some() {
                items.push((" ←", " Back ", Hit::Key(Left)));
            } else if app.debug.inspect.pane == Pane::Watches {
                items.extend([
                    (" Ins", if short { " " } else { " Add " }, Hit::Key(Insert)),
                    (" F2", if short { " " } else { " Edit " }, Hit::Key(F(2))),
                    (
                        " Del",
                        if short { " " } else { " Remove " },
                        Hit::Key(Delete),
                    ),
                ]);
            }
            items.push((
                " Enter",
                if short { " " } else { " Inspect " },
                Hit::Key(Enter),
            ));
            status = buttons(mouse, footer, &items);
        }
        Mode::Help(viewer) => status = draw_help(f, mouse, footer, viewer),
        Mode::Position(..) => {
            status = buttons(
                mouse,
                footer,
                &[
                    (" Enter", " OK  ", Hit::Key(KeyCode::Enter)),
                    (" Esc", " Cancel  ", Hit::Key(KeyCode::Esc)),
                    (" Arrows", " Move   ", Hit::Panel),
                    (" Shift+Arrows", " Resize", Hit::Panel),
                ],
            );
        }
        Mode::Compiling(action) | Mode::Compiled(action, ..) => {
            let action = *action;
            let done = app.job.is_none();
            let (progress, elapsed) = if let Some(job) = &app.job {
                (job.progress(), job.started.elapsed())
            } else if let Mode::Compiled(_, progress, elapsed) = &app.mode {
                (progress.clone(), *elapsed)
            } else {
                unreachable!()
            };
            let title = match (action, done) {
                (Action::Check, true) => "Check complete",
                (Action::Check, false) => "Checking",
                (_, true) => "Make complete",
                _ => "Making",
            };
            let inner = panel(f, mouse, centered(area, 54, 10), title);
            let target = app.project.target().unwrap();
            let last = if progress.last.is_empty() {
                "Waiting for Cargo"
            } else {
                &progress.last
            };
            let hint = if done {
                "Success. Press any key."
            } else if progress.cancelled {
                "Cancelling..."
            } else {
                "Esc cancels compilation"
            };
            let lines = vec![
                Line::from(format!(" Project   {}", target.package)),
                Line::from(format!(" Target    {}", target.name)),
                Line::from(format!(" Last      {last}")).fg(BLUE),
                Line::from(""),
                Line::from(format!(
                    " Built {:<5} Cached {:<5} {:>5.1}s",
                    progress.built,
                    progress.fresh,
                    elapsed.as_secs_f32()
                )),
                Line::from(format!(
                    " Errors {:<8} Warnings {}",
                    progress.errors, progress.warnings
                ))
                .fg(RED),
                Line::from(""),
                Line::from(hint).centered().fg(WHITE).bg(TEAL),
            ];
            mouse.register(row(inner, inner.bottom() - 1), Hit::Key(KeyCode::Esc));
            f.render_widget(Paragraph::new(lines).style(bar()), inner);
            status = buttons(
                mouse,
                footer,
                &[(
                    " Esc",
                    if done { " Return" } else { " Cancel" },
                    Hit::Key(KeyCode::Esc),
                )],
            );
        }
        Mode::Create(setup) => {
            let inner = panel(f, mouse, centered(area, 64, 10), "New project");
            for (i, t) in TEMPLATES.iter().enumerate() {
                let selected = setup.template == i;
                let line = if selected {
                    format!(" (•) {}", t.label())
                } else {
                    format!(" ( ) {}", t.label())
                };
                let r = row(inner, inner.y + i as u16);
                mouse.register(r, Hit::Template(i));
                f.render_widget(
                    Paragraph::new(line).style(if selected { colors(WHITE, BLUE) } else { bar() }),
                    r,
                );
            }
            let dir = row(inner, inner.y + 4);
            mouse.register(dir, Hit::Key(KeyCode::F(3)));
            let mut parent = dir;
            parent.x += 11;
            parent.width -= 11;
            let location = setup.directory.display().to_string();
            let offset = Line::from(location.as_str())
                .width()
                .saturating_sub(parent.width as usize);
            f.render_widget(Paragraph::new("[ Folder ]").style(colors(BLACK, TEAL)), dir);
            f.render_widget(
                Paragraph::new(location)
                    .scroll((0, offset as u16))
                    .style(bar()),
                parent,
            );
            f.render_widget(
                match &setup.error {
                    Some(msg) => Paragraph::new(msg.as_str()).style(colors(RED, SILVER)),
                    None => Paragraph::new("Project name or path").style(bar()),
                },
                row(inner, inner.y + 5),
            );
            let input = Line::from(vec![setup.name.as_str().into(), " ".bg(WHITE)]);
            let scroll = input.width().saturating_sub(inner.width as usize);
            f.render_widget(
                Paragraph::new(input)
                    .scroll((0, scroll as u16))
                    .style(colors(GOLD, BLUE)),
                row(inner, inner.y + 6),
            );
            let controls = buttons(
                mouse,
                row(inner, inner.y + 7),
                &[
                    ("Enter", " Create", Hit::Key(KeyCode::Enter)),
                    (" F3", " Folder ", Hit::Key(KeyCode::F(3))),
                    (" Esc", " Cancel", Hit::Key(KeyCode::Esc)),
                ],
            );
            f.render_widget(
                Paragraph::new(controls).style(bar()),
                row(inner, inner.y + 7),
            );
            status = " ↑ ↓  Template    Enter  Create".into();
        }
        Mode::Inspect(last) => {
            let r = panel(f, mouse, centered(area, 62, 8), "Inspect key");
            let result = match last {
                None => "Waiting for a key...".to_owned(),
                Some(k) => {
                    let modifiers = if k.modifiers.is_empty() {
                        String::new()
                    } else {
                        format!("{}+", k.modifiers)
                    };
                    format!("{modifiers}{}   →   {}", k.code, crate::menu::describe(*k))
                }
            };
            let lines = vec![
                "Press a shortcut to see what reaches the editor.".into(),
                "".into(),
                Line::from(result).style(colors(WHITE, BLUE)),
                "".into(),
                "If nothing changes, the key may have been intercepted.".into(),
                "No commands run here. Press Esc to return.".into(),
            ];
            f.render_widget(Paragraph::new(lines).style(bar()), r);
            status = buttons(
                mouse,
                footer,
                &[(" Esc", "  Return", Hit::Key(KeyCode::Esc))],
            );
        }
        Mode::Menu(m, selected) => {
            status = " Alt prefix   X Exit   1-9 Window   F9 Check   Arrows Navigate   Esc Cancel"
                .into();
            if let Some(sel) = selected {
                let items = crate::menu::items(*m, &app.closed);
                *sel = (*sel).min(items.len() - 1);
                let visible = items.len().min(area.height as usize - 4);
                let first = (*sel + 1).saturating_sub(visible);
                let r = Rect::new(menu_x.min(area.width - 32), 1, 30, visible as u16 + 2);
                let inner = panel(f, mouse, r, "");
                for (i, (a, label, shortcut, hint)) in
                    items.iter().enumerate().skip(first).take(visible)
                {
                    let check = if *a == Action::Release && app.project.release {
                        "✓ "
                    } else {
                        "  "
                    };
                    let mut line = vec![check.into()];
                    line.extend(hot(label));
                    line.push(
                        format!(
                            "{shortcut:>width$}",
                            width =
                                25usize.saturating_sub(line.iter().map(Span::width).sum::<usize>())
                        )
                        .into(),
                    );
                    let style = if *sel == i {
                        status = format!(" {hint}").into();
                        bar().bg(TEAL)
                    } else {
                        bar()
                    };
                    let item_rect = row(inner, inner.y + (i - first) as u16);
                    mouse.register(item_rect, Hit::Item(i));
                    f.render_widget(Paragraph::new(Line::from(line)).style(style), item_rect);
                }
            }
        }
        Mode::Local(at, selected) => {
            let (at, selected) = (*at, *selected);
            let w = &app.windows[app.active];
            let pos = w.text.screen_cursor();
            let (top, left) = w.text.scroll_offset();
            let bounds = if app.zoom {
                editor
            } else {
                app.window_rect(app.active)
            };
            let cursor = Position::new(
                bounds.x
                    + 1
                    + pos
                        .col
                        .saturating_sub(left as usize)
                        .min(bounds.width as usize - 2) as u16,
                bounds.y
                    + 1
                    + pos
                        .row
                        .saturating_sub(top as usize)
                        .min(bounds.height as usize - 2) as u16,
            );
            let point = at.unwrap_or(cursor);
            let height = crate::menu::LOCAL.len() as u16 + 2;
            let r = Rect::new(
                point.x.min(area.width - 28),
                point.y.min(area.height - height - 1),
                26,
                height,
            );
            let inner = panel(f, mouse, r, "");
            for (i, (_, label)) in crate::menu::LOCAL.iter().enumerate() {
                let line = row(inner, inner.y + i as u16);
                mouse.register(line, Hit::Choice(i));
                let style = if i == selected { bar().bg(TEAL) } else { bar() };
                f.render_widget(Paragraph::new(Line::from(hot(label))).style(style), line);
            }
            status = list_controls(mouse, footer);
        }
        Mode::About => {
            let inner = panel(f, mouse, centered(area, 48, 10), "About");
            let graphic = vec![
                Line::from(" ▄ ▄██████▄ ▄ ").fg(Color::LightRed),
                Line::from(" ▀█▀█ ▄▄ █▀█▀ ").fg(Color::LightRed),
                Line::from(" ▀  ▀▀▀▀▀▀  ▀ ").fg(Color::LightRed),
                Line::from(concat!("Turbo Rust  ", env!("CARGO_PKG_VERSION")))
                    .fg(GOLD)
                    .bold(),
                Line::from("A Rust IDE for the terminal").fg(WHITE),
            ];
            f.render_widget(
                Paragraph::new(graphic)
                    .centered()
                    .style(colors(WHITE, BLUE)),
                Rect { height: 5, ..inner },
            );
            dialog_button(
                f,
                mouse,
                inner.x + inner.width / 2 - 5,
                inner.y + 6,
                "OK",
                KeyCode::Enter,
                true,
            );
            status = " Enter or Esc to close".into();
        }
        Mode::Lookup(..) => {
            let inner = panel(f, mouse, centered(area, 38, 3), "rust-analyzer");
            f.render_widget(Paragraph::new("Looking up symbol...").style(bar()), inner);
            status = buttons(
                mouse,
                footer,
                &[(" Esc", " Cancel", Hit::Key(KeyCode::Esc))],
            );
        }
        Mode::Locations(title, items, i) => {
            let names = items.iter().map(|p| p.label(&app.project.root)).collect();
            choices(f, mouse, title, names, *i);
            status = list_controls(mouse, footer);
        }
        Mode::Choose(i) => {
            let names = app.project.targets.iter().map(|t| t.label()).collect();
            choices(f, mouse, "Primary target", names, *i);
            status = list_controls(mouse, footer);
        }
        Mode::Recent(roots, i) => {
            let names = roots.iter().map(|p| p.display().to_string()).collect();
            choices(f, mouse, "Recent projects", names, *i);
            status = list_controls(mouse, footer);
        }
        Mode::Browse(paths, i, purpose) => {
            let (title, dir) = match purpose {
                Browser::Folder(_) => ("Folder", paths[0].as_path()),
                Browser::File => ("Open", paths[0].parent().unwrap()),
                Browser::Project => ("Open Cargo.toml", paths[0].parent().unwrap()),
            };
            let names = paths
                .iter()
                .map(|p| {
                    if matches!(purpose, Browser::Folder(_)) && p == dir {
                        return "[ Use this folder ]".into();
                    }
                    if p.ends_with("..") {
                        return "../".into();
                    }
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    if p.is_dir() {
                        format!("{name}/")
                    } else {
                        name.into_owned()
                    }
                })
                .collect();
            choices(
                f,
                mouse,
                &format!("{title}  •  {}", dir.display()),
                names,
                *i,
            );
            status = list_controls(mouse, footer);
        }
        Mode::Info(title, msg, scroll) => {
            let r = centered(area, 76, msg.lines().count().clamp(6, 22) as u16 + 4);
            let inner = panel(f, mouse, r, title);
            let text = Paragraph::new(msg.as_str())
                .wrap(Wrap { trim: false })
                .style(bar());
            let last = text
                .line_count(inner.width)
                .saturating_sub(inner.height as usize);
            *scroll = (*scroll as usize).min(last) as u16;
            f.render_widget(text.scroll((*scroll, 0)), inner);
            status = buttons(
                mouse,
                footer,
                &[
                    (" ↑", " Up  ", Hit::Key(KeyCode::Up)),
                    (" ↓", " Down  ", Hit::Key(KeyCode::Down)),
                    (" PgUp", " ", Hit::Key(KeyCode::PageUp)),
                    (" PgDn", " ", Hit::Key(KeyCode::PageDown)),
                    (" Esc", " Return", Hit::Key(KeyCode::Esc)),
                ],
            );
        }
        Mode::Prompt(action, s) => {
            let title = match action {
                Action::New => "New file • relative to workspace",
                Action::GoLine => "Go to line number",
                Action::AddWatch => "Add watch • expression",
                Action::EditWatch => "Edit watch • expression",
                _ => "Find",
            };
            let r = panel(f, mouse, centered(area, 60, 7), title);
            let x = r.x + r.width / 2 - 12;
            dialog_button(f, mouse, x, r.y + 3, "OK", KeyCode::Enter, true);
            dialog_button(f, mouse, x + 13, r.y + 3, "Cancel", KeyCode::Esc, false);
            let input = Line::from(vec![s.as_str().into(), " ".bg(WHITE)]);
            let scroll = input.width().saturating_sub(r.width as usize);
            f.render_widget(
                Paragraph::new(input)
                    .style(colors(GOLD, BLUE))
                    .scroll((0, scroll as u16)),
                row(r, r.y + 1),
            );
            status = buttons(
                mouse,
                footer,
                &[
                    (" Enter", "  Accept   ", Hit::Key(KeyCode::Enter)),
                    (" Esc", "  Cancel", Hit::Key(KeyCode::Esc)),
                ],
            );
        }
        Mode::Confirm(_) | Mode::Switch(..) => {
            let title = if matches!(app.mode, Mode::Switch(..)) {
                "Save all before switching?"
            } else if matches!(app.mode, Mode::Confirm(Action::Quit)) {
                "Save all changes before exiting?"
            } else {
                "Save changes before closing?"
            };
            let r = panel(f, mouse, centered(area, 52, 5), title);
            let mut controls = row(r, r.y + 1);
            controls.x += controls.width.saturating_sub(31) / 2;
            controls.width = r.right() - controls.x;
            let line = buttons(
                mouse,
                controls,
                &[
                    ("Y", " Save    ", Hit::Key(KeyCode::Char('y'))),
                    ("N", " Discard    ", Hit::Key(KeyCode::Char('n'))),
                    ("Esc", " Cancel", Hit::Key(KeyCode::Esc)),
                ],
            );
            f.render_widget(Paragraph::new(line).style(bar()), controls);
            status = " Unsaved changes".into();
        }
    }
    f.render_widget(
        Paragraph::new(status).style(bar()),
        row(area, area.height - 1),
    );
}

fn draw_inspector(f: &mut Frame, app: &App, mouse: &mut Mouse, r: Rect) {
    use Action::*;
    let inspector = &app.debug.inspect;
    let focused = matches!(app.mode, Mode::DebugPane);
    let accepts = focused || matches!(app.mode, Mode::Edit);
    let mut block = Block::bordered().style(colors(CYAN, BLUE));
    if focused {
        block = block.border_type(BorderType::Double);
    }
    let inner = block.inner(r);
    f.render_widget(block, r);
    let mut x = inner.x;
    for (text, action, selected) in [
        (" Locals ", Locals, inspector.pane == Pane::Locals),
        (" Watches ", Watches, inspector.pane == Pane::Watches),
        (" Stack ", CallStack, inspector.pane == Pane::Stack),
        (" + ", AddWatch, false),
        (" Output ", DebugLog, false),
    ] {
        let text = if inner.width < 40 { text.trim() } else { text };
        let rect = Rect::new(x, r.y, text.len() as u16, 1);
        if accepts {
            mouse.register(rect, Hit::Command(action));
        }
        f.render_widget(
            Paragraph::new(text).style(if selected {
                colors(BLACK, CYAN)
            } else {
                colors(WHITE, BLUE)
            }),
            rect,
        );
        x = rect.right() + 1;
    }
    let label = if let Some(frame) = inspector.frame() {
        let file = frame
            .source
            .as_ref()
            .map_or("source unavailable".into(), |loc| {
                let path = loc
                    .path
                    .strip_prefix(&app.project.root)
                    .unwrap_or(&loc.path);
                if inner.width < 50 {
                    format!(
                        "{}:{}",
                        path.file_name().unwrap_or_default().to_string_lossy(),
                        loc.line
                    )
                } else {
                    format!("{}:{}", path.display(), loc.line)
                }
            });
        format!(" #{}  {}   {}", inspector.selected, frame.name, file)
    } else if app.debug.active() {
        format!(" {}", app.report.status)
    } else {
        " Watches refresh at each stop".into()
    };
    let title = if let Some(path) = inspector.path() {
        format!(" {path}   ← Back")
    } else {
        label
    };
    f.render_widget(
        Paragraph::new(title).style(colors(GOLD, BLUE)),
        row(inner, inner.y),
    );
    let height = inner.height as usize - 1;
    let count = inspector.count();
    if count == 0 {
        f.render_widget(
            Paragraph::new(format!(" {}", inspector.empty_message())).style(colors(SILVER, BLUE)),
            row(inner, inner.y + 1),
        );
    }
    let start = inspector
        .row
        .saturating_sub(height / 2)
        .min(count.saturating_sub(height));
    for i in start..count.min(start + height) {
        let rect = row(inner, inner.y + 1 + (i - start) as u16);
        let highlighted = focused && i == inspector.row;
        let style = if highlighted {
            colors(BLACK, TEAL)
        } else {
            colors(WHITE, BLUE)
        };
        let accent = if highlighted { BLACK } else { CYAN };
        let line = if inspector.pane == Pane::Stack {
            let frame = &inspector.frames[i];
            let marker = if i == inspector.selected { "►" } else { " " };
            let source = frame
                .source
                .as_ref()
                .map(|loc| {
                    format!(
                        "{}:{}",
                        loc.path.file_name().unwrap_or_default().to_string_lossy(),
                        loc.line
                    )
                })
                .unwrap_or_default();
            Line::from(vec![
                format!("{marker}{i:>2}  ").fg(accent),
                frame.name.as_str().into(),
                format!("  {source}").fg(accent),
            ])
        } else {
            let v = &inspector.values()[i];
            let marker = if v.expandable() { "▸" } else { " " };
            let text = if v.value.is_empty() { "—" } else { &v.value };
            let color = if highlighted {
                BLACK
            } else if v.error {
                Color::LightRed
            } else {
                GOLD
            };
            Line::from(vec![
                format!("{marker} {} = ", v.name).into(),
                text.fg(color),
                format!("   {}", v.ty).fg(accent),
            ])
        };
        f.render_widget(Paragraph::new(line).style(style), rect);
        if accepts {
            mouse.register(rect, Hit::DebugRow(i));
        }
    }
    if count > height {
        let pos = format!(" {}/{} ", inspector.row + 1, count);
        let rect = Rect::new(
            r.right() - pos.len() as u16 - 2,
            r.bottom() - 1,
            pos.len() as u16,
            1,
        );
        f.render_widget(Paragraph::new(pos).style(colors(CYAN, BLUE)), rect);
    }
}

fn draw_help(
    f: &mut Frame,
    mouse: &mut Mouse,
    footer: Rect,
    viewer: &mut crate::help::Help,
) -> Line<'static> {
    use crate::help::Page;
    use KeyCode::*;
    match &mut viewer.page {
        Page::Index(search) => {
            let r = panel(f, mouse, centered(f.area(), 68, 18), "Help index");
            let query = Line::from(vec![
                " Find  ".fg(CYAN),
                search.query.as_str().into(),
                " ".bg(WHITE),
            ]);
            let offset = query.width().saturating_sub(r.width as usize);
            f.render_widget(
                Paragraph::new(query)
                    .style(colors(GOLD, BLUE))
                    .scroll((0, offset as u16)),
                row(r, r.y),
            );
            let hint = match &search.missing {
                Some(word) => format!(" No entry for {word}"),
                None if search.results.is_empty() => " No matches. Backspace to edit.".into(),
                None if search.results.len() == 1 => " 1 entry  •  Enter to open".into(),
                None => format!(" {} entries  •  Type to filter", search.results.len()),
            };
            f.render_widget(Paragraph::new(hint).style(bar()), row(r, r.y + 1));
            let height = r.height as usize - 2;
            let start = search
                .selected
                .saturating_sub(height / 2)
                .min(search.results.len().saturating_sub(height));
            for (y, entry) in search.results.iter().skip(start).take(height).enumerate() {
                let i = start + y;
                let rect = row(r, r.y + 2 + y as u16);
                let selected = i == search.selected;
                let style = if selected { colors(WHITE, BLUE) } else { bar() };
                let section = if selected { CYAN } else { BLUE };
                let mut line = Line::from(vec![
                    format!(" {:<6}", entry.section).fg(section),
                    format!("{:<18}", entry.name).into(),
                ]);
                if r.width >= 48 {
                    let room = r.width as usize - line.width();
                    let mut preview = entry.topic.summary.chars().take(room).collect::<String>();
                    if preview.len() < entry.topic.summary.len() {
                        preview.pop();
                        preview.push('…');
                    }
                    line.push_span(preview);
                }
                mouse.register(rect, Hit::HelpLink(i));
                f.render_widget(Paragraph::new(line).style(style), rect);
            }
            buttons(
                mouse,
                footer,
                &[
                    (" Enter", " Open  ", Hit::Key(Enter)),
                    (" ←", " Back  ", Hit::Key(Left)),
                    (" Esc", " Close  ", Hit::Key(Esc)),
                    (" ↑", " Up  ", Hit::Key(Up)),
                    (" ↓", " Down", Hit::Key(Down)),
                ],
            )
        }
        Page::Topic {
            entry,
            link,
            scroll,
            max_scroll,
        } => {
            let title = format!("{}  •  {}", entry.section, entry.name);
            let r = panel(f, mouse, centered(f.area(), 68, 14), &title);
            let body = Rect::new(r.x, r.y, r.width, r.height - 2);
            let mut lines = vec![Line::from(entry.topic.summary).fg(WHITE), Line::default()];
            lines.extend(entry.topic.example.lines().map(|s| Line::from(s).fg(GOLD)));
            let text = Paragraph::new(lines)
                .style(colors(WHITE, BLUE))
                .wrap(Wrap { trim: false });
            *max_scroll = text
                .line_count(body.width)
                .saturating_sub(body.height as usize) as u16;
            *scroll = (*scroll).min(*max_scroll);
            f.render_widget(text.scroll((*scroll, 0)), body);
            let hint = if *max_scroll > 0 {
                "See also          ↑ ↓ Scroll"
            } else {
                "See also"
            };
            f.render_widget(Paragraph::new(hint).style(bar()), row(r, r.bottom() - 2));
            let mut x = r.x;
            for (i, name) in entry.topic.links.iter().enumerate() {
                let rect = Rect::new(x, r.bottom() - 1, name.len() as u16 + 2, 1);
                mouse.register(rect, Hit::HelpLink(i));
                let style = if i == *link {
                    colors(WHITE, BLUE)
                } else {
                    colors(BLUE, SILVER).underlined()
                };
                f.render_widget(Paragraph::new(format!(" {name} ")).style(style), rect);
                x = rect.right();
            }
            let controls = [
                (" F1", " Index  ", Hit::Key(F(1))),
                (" ←", " Back  ", Hit::Key(Left)),
                (" Esc", " Close  ", Hit::Key(Esc)),
                (" Tab", " Next link  ", Hit::Key(Tab)),
                (" Enter", " Follow", Hit::Key(Enter)),
            ];
            let count = if footer.width < 60 { 3 } else { 5 };
            buttons(mouse, footer, &controls[..count])
        }
    }
}

fn draw_scrollbar(f: &mut Frame, mouse: &mut Mouse, bar: ScrollBar, editing: bool) {
    let r = bar.area;
    if editing {
        mouse.register(r, Hit::Scroll(bar));
    }
    let vertical = r.width == 1;
    let (first, last) = if vertical {
        ("▲", "▼")
    } else {
        ("◄", "►")
    };
    let len = r.width.max(r.height);
    for i in 0..len {
        let symbol = if i == 0 {
            first
        } else if i == len - 1 {
            last
        } else if i == bar.thumb {
            "■"
        } else {
            "░"
        };
        let p = if vertical {
            (r.x, r.y + i)
        } else {
            (r.x + i, r.y)
        };
        f.buffer_mut()[p]
            .set_symbol(symbol)
            .set_fg(BLUE)
            .set_bg(CYAN);
    }
}

fn draw_windows(f: &mut Frame, app: &mut App, mouse: &mut Mouse, desktop: Rect) {
    let editing = matches!(app.mode, Mode::Edit | Mode::DebugPane);
    let pattern = "░".repeat(desktop.width as usize);
    f.render_widget(
        Paragraph::new(vec![Line::from(pattern); desktop.height as usize])
            .style(colors(BLUE, TEAL)),
        desktop,
    );
    if app.windows.is_empty() {
        let mid = desktop.y + desktop.height / 2;
        for (dy, text, action) in [
            (0, " File > New project... ", Action::NewProject),
            (1, " Project > Open project... ", Action::OpenProject),
            (2, " F3  Open file ", Action::Open),
        ] {
            let w = text.len() as u16;
            let r = Rect::new((desktop.width - w) / 2, mid - 1 + dy, w, 1);
            if editing {
                mouse.register(r, Hit::Command(action));
            }
            f.render_widget(Paragraph::new(text).style(bar()), r);
        }
        return;
    }
    let mut order: Vec<_> = (0..app.windows.len()).collect();
    order.sort_by_key(|&i| app.windows[i].layer);
    for i in order {
        let active = i == app.active;
        if app.zoom && !active {
            continue;
        }
        let r = match app.mode {
            _ if app.zoom => desktop,
            Mode::Position(rect, _) if active => crate::desktop::adjust(rect, desktop, false, 0, 0),
            _ => app.window_rect(i),
        };
        let w = &mut app.windows[i];
        let path = w.path.strip_prefix(&app.project.root).unwrap_or(&w.path);
        let dirty = if w.dirty { " *" } else { "" };
        let pos = w.text.cursor();
        let mut frame = Block::bordered()
            .style(colors(if active { CYAN } else { SILVER }, BLUE))
            .title_bottom(format!(" {}:{} ", pos.0 + 1, pos.1 + 1));
        if active {
            frame = frame
                .border_type(BorderType::Double)
                .title(" [■] ".fg(WHITE))
                .title(
                    Line::from(format!(" {} [↕] ", i + 1))
                        .fg(WHITE)
                        .right_aligned(),
                );
            if !app.zoom {
                frame = frame.title_bottom(Line::from(" ◢").right_aligned());
            }
        } else {
            frame = frame.title(Line::from(format!(" {} ", i + 1)).right_aligned());
        }
        let inner = frame.inner(r);
        f.render_widget(Clear, r);
        f.render_widget(frame, r);
        // Leave the controls visible even for long paths and narrow tiles.
        let title = Rect::new(r.x + 6, r.y, r.width - 14, 1);
        let label = format!(" {}{dirty} ", path.display());
        let caption = Line::from(label).fg(if active { WHITE } else { SILVER });
        let overflow = caption.width().saturating_sub(title.width as usize);
        if overflow > 0 {
            f.render_widget(Paragraph::new(caption).scroll((0, overflow as u16)), title);
        } else {
            f.render_widget(caption.centered(), title);
        }
        if editing {
            mouse.register(r, Hit::Command(Action::Window(i)));
            mouse.register(inner, Hit::Editor(i));
            if !app.zoom {
                mouse.register(row(r, r.y), Hit::Frame(i, false));
                mouse.register(
                    Rect::new(r.right() - 2, r.bottom() - 1, 2, 1),
                    Hit::Frame(i, true),
                );
            }
            if active {
                mouse.register(Rect::new(r.x + 2, r.y, 3, 1), Hit::Command(Action::Close));
                mouse.register(
                    Rect::new(r.right() - 5, r.y, 3, 1),
                    Hit::Command(Action::Zoom),
                );
            }
        }
        w.text.set_style(colors(GOLD, BLUE));
        w.text.set_cursor_line_style(Style::new());
        w.text.set_cursor_style(if active {
            colors(BLUE, WHITE)
        } else {
            colors(GOLD, BLUE)
        });
        w.text.set_selection_style(colors(BLACK, TEAL));
        w.text.set_search_style(colors(BLACK, GOLD));
        f.render_widget(&w.text, inner);
        if active {
            let (top, left) = w.text.scroll_offset();
            let vertical = Rect::new(inner.right(), inner.y, 1, inner.height);
            if let Some(bar) = ScrollBar::new(vertical, inner.height, w.text.lines().len(), top) {
                draw_scrollbar(f, mouse, bar, editing);
            }
            // Leave space for the position indicator and the resize handle.
            let start = inner.x + 14;
            let track = Rect::new(
                start,
                inner.bottom(),
                (inner.right() - 2).saturating_sub(start),
                1,
            );
            let line = &w.text.lines()[pos.0];
            let cells = crate::syntax::advance(0, line, w.text.tab_length().max(1) as usize);
            if let Some(bar) = ScrollBar::new(track, inner.width, cells + 1, left) {
                draw_scrollbar(f, mouse, bar, editing);
            }
        }
        if path.extension().is_some_and(|s| s == "rs") {
            highlight(f, inner, w, active);
            let points = app.debug.points.get(&w.path);
            let pc = app.debug.location.as_ref().filter(|p| p.path == w.path);
            let caller = app
                .debug
                .inspect
                .frame()
                .and_then(|frame| frame.source.as_ref())
                .filter(|p| app.debug.inspect.selected != 0 && p.path == w.path);
            let top = w.text.scroll_offset().0 as usize;
            for y in inner.y..inner.bottom() {
                let line = top + (y - inner.y) as usize + 1;
                if line > w.text.lines().len() {
                    break;
                }
                if editing {
                    mouse.register(Rect::new(r.x, y, 1, 1), Hit::Breakpoint(i, line));
                }
                let stop = pc.is_some_and(|p| p.line == line);
                let marked = points.is_some_and(|set| set.contains(&line));
                let selected = caller.is_some_and(|p| p.line == line);
                if marked || stop || selected {
                    let buf = f.buffer_mut();
                    buf[(r.x, y)]
                        .set_symbol(if stop {
                            "▶"
                        } else if selected {
                            "◆"
                        } else {
                            "●"
                        })
                        .set_fg(if marked { GOLD } else { BLACK })
                        .set_bg(if marked { RED } else { CYAN });
                    for x in inner.x..inner.right() {
                        let cell = &mut buf[(x, y)];
                        if cell.bg == BLUE {
                            cell.set_bg(if stop {
                                CYAN
                            } else if selected {
                                GOLD
                            } else {
                                RED
                            })
                            .set_fg(if stop || selected {
                                BLACK
                            } else {
                                WHITE
                            });
                        }
                    }
                }
            }
        }
    }
}

fn list_controls(mouse: &mut Mouse, footer: Rect) -> Line<'static> {
    buttons(
        mouse,
        footer,
        &[
            (" ↑", " Up  ", Hit::Key(KeyCode::Up)),
            (" ↓", " Down  ", Hit::Key(KeyCode::Down)),
            (" Enter", " Open  ", Hit::Key(KeyCode::Enter)),
            (" Esc", " Cancel", Hit::Key(KeyCode::Esc)),
        ],
    )
}

fn choices(f: &mut Frame, mouse: &mut Mouse, title: &str, names: Vec<String>, i: usize) {
    let inner = panel(
        f,
        mouse,
        centered(f.area(), 68, (names.len().min(15) + 2) as u16),
        title,
    );
    let height = inner.height as usize;
    let offset = i
        .saturating_sub(height / 2)
        .min(names.len().saturating_sub(height));
    for (y, name) in names
        .iter()
        .skip(offset)
        .take(inner.height as usize)
        .enumerate()
    {
        mouse.register(row(inner, inner.y + y as u16), Hit::Choice(offset + y));
        let style = if offset + y == i {
            colors(WHITE, BLUE)
        } else {
            bar()
        };
        let offset = Line::from(name.as_str())
            .width()
            .saturating_sub(inner.width as usize);
        f.render_widget(
            Paragraph::new(name.as_str())
                .scroll((0, offset as u16))
                .style(style),
            row(inner, inner.y + y as u16),
        );
    }
}

// Keep the cursor, selection and search styling supplied by TextArea.
fn highlight(f: &mut Frame, area: Rect, editor: &crate::Editor, active: bool) {
    use crate::syntax::Style::*;
    let (top, left) = editor.text.scroll_offset();
    let left = left as usize;
    let right = left + area.width as usize;
    let syntax = editor.syntax();
    let pair = if active { editor.bracket_pair() } else { None };
    let buf = f.buffer_mut();
    for y in area.y..area.bottom() {
        let row = top as usize + (y - area.y) as usize;
        let Some(spans) = syntax.rows.get(row) else {
            break;
        };
        for (columns, style) in spans {
            if columns.start >= right {
                break;
            }
            let fg = match style {
                Comment => CYAN,
                String => Color::LightMagenta,
                Number => Color::LightGreen,
                Keyword => WHITE,
                Bracket(col) if pair.is_some_and(|(a, b)| a == (row, *col) || b == (row, *col)) => {
                    BLACK
                }
                Bracket(_) => continue,
            };
            for x in columns.start.max(left)..columns.end.min(right) {
                let cell = &mut buf[(area.x + (x - left) as u16, y)];
                if cell.bg == BLUE {
                    cell.set_fg(fg);
                    if matches!(style, Bracket(_)) {
                        cell.set_bg(CYAN);
                    }
                }
            }
        }
    }
}
