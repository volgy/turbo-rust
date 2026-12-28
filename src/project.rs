// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    io,
    path::{Path, PathBuf},
    process::Command,
};

use cargo_metadata::{Message, MetadataCommand, diagnostic::DiagnosticLevel};

pub struct Target {
    pub package: String,
    pub flag: &'static str,
    pub name: String,
    pub source: PathBuf,
    default: bool,
}

impl Target {
    pub fn label(&self) -> String {
        format!("{} {} {}", self.package, self.flag, self.name)
    }
}

pub struct Project {
    pub root: PathBuf,
    pub targets: Vec<Target>,
    pub selected: Option<usize>,
    pub release: bool,
}

impl Project {
    pub fn load(start: &Path) -> io::Result<Self> {
        // Cargo and the editor can use different Windows path prefixes.
        let start = start.canonicalize()?;
        let dir = if start.is_dir() {
            start.as_path()
        } else {
            start.parent().unwrap()
        };
        let meta = MetadataCommand::new()
            .current_dir(dir)
            .no_deps()
            .exec()
            .map_err(io::Error::other)?;
        let mut targets = Vec::new();
        for pkg in meta.workspace_packages() {
            let bins = pkg.targets.iter().filter(|t| t.is_bin()).count();
            for t in &pkg.targets {
                let flag = if t.is_bin() {
                    "--bin"
                } else if t.is_example() && t.crate_types.contains(&cargo_metadata::CrateType::Bin)
                {
                    "--example"
                } else if !t.is_example() && !t.is_test() && !t.is_bench() && !t.is_custom_build() {
                    "--lib"
                } else {
                    continue;
                };
                let default = match flag {
                    "--bin" => pkg.default_run.as_ref().map_or(bins == 1, |b| b == &t.name),
                    "--lib" => bins == 0,
                    _ => false,
                };
                targets.push(Target {
                    package: pkg.name.to_string(),
                    flag,
                    name: t.name.clone(),
                    source: t
                        .src_path
                        .as_std_path()
                        .canonicalize()
                        .unwrap_or_else(|_| t.src_path.clone().into_std_path_buf()),
                    default,
                });
            }
        }
        // An explicit source path wins, then the closest package's default.
        let manifest = dir
            .ancestors()
            .map(|d| d.join("Cargo.toml"))
            .find(|p| p.is_file());
        let package = manifest.and_then(|file| {
            meta.packages.iter().find(|p| {
                p.manifest_path
                    .as_std_path()
                    .canonicalize()
                    .is_ok_and(|path| path == file)
            })
        });
        let mut candidates = targets
            .iter()
            .enumerate()
            .filter(|(_, t)| t.default && package.is_none_or(|p| p.name.as_str() == t.package))
            .map(|(i, _)| i);
        let first = candidates.next();
        let selected = targets
            .iter()
            .position(|t| t.source == start)
            .or_else(|| first.filter(|_| candidates.next().is_none()));
        Ok(Self {
            root: meta.workspace_root.as_std_path().canonicalize()?,
            targets,
            selected,
            release: false,
        })
    }

    pub fn target(&self) -> Option<&Target> {
        self.selected.map(|i| &self.targets[i])
    }

    pub fn command(&self, verb: &str) -> io::Result<Command> {
        let t = self
            .target()
            .ok_or_else(|| io::Error::other("Choose Project > Target first"))?;
        let debug = verb == "debug";
        if debug && t.flag == "--lib" {
            return Err(io::Error::other("Choose a binary or example to debug"));
        }
        let verb = if debug { "build" } else { verb };
        let mut cmd = Command::new("cargo");
        cmd.current_dir(&self.root).args([verb, "-p", &t.package]);
        if verb != "test" {
            if verb == "run" && t.flag == "--lib" {
                return Err(io::Error::other(
                    "Library selected. Use Run > Test or choose a binary.",
                ));
            }
            cmd.arg(t.flag);
            if t.flag != "--lib" {
                cmd.arg(&t.name);
            }
        }
        if self.release && !debug {
            cmd.arg("--release");
        }
        Ok(cmd)
    }
}

pub struct Issue {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub summary: String,
    pub detail: String,
    pub error: bool,
}

#[derive(Default)]
pub struct Report {
    pub status: String,
    pub issues: Vec<Issue>,
    pub index: usize,
    pub log: String,
    pub executable: Option<PathBuf>,
}

pub fn build(mut cmd: Command) -> io::Result<Report> {
    let output = cmd.arg("--message-format=json").output()?;
    let mut issues = Vec::new();
    let mut executable = None;
    let mut log = String::from_utf8_lossy(&output.stderr).into_owned();
    for msg in Message::parse_stream(&output.stdout[..]) {
        let msg = match msg? {
            Message::CompilerArtifact(a) if a.target.is_bin() || a.target.is_example() => {
                if let Some(path) = a.executable {
                    executable = Some(path.into_std_path_buf());
                }
                continue;
            }
            Message::CompilerMessage(msg) => msg,
            _ => continue,
        };
        let d = msg.message;
        let detail = d.to_string();
        log.push_str(&detail);
        if let Some(s) = d.spans.iter().find(|s| s.is_primary) {
            issues.push(Issue {
                path: cmd.get_current_dir().unwrap().join(&s.file_name),
                line: s.line_start,
                column: s.column_start,
                error: d.level == DiagnosticLevel::Error,
                summary: format!(
                    "{}:{}:{}  {}",
                    s.file_name, s.line_start, s.column_start, d.message
                ),
                detail,
            });
        }
    }
    issues.sort_by_key(|i| !i.error);
    let status = if output.status.success() {
        "Success"
    } else {
        "Failed"
    };
    Ok(Report {
        status: status.into(),
        issues,
        log,
        executable,
        index: 0,
    })
}
