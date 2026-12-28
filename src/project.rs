// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Instant,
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

#[derive(Default, Clone)]
pub struct Progress {
    pub last: String,
    pub built: usize,
    pub fresh: usize,
    pub warnings: usize,
    pub errors: usize,
    pub cancelled: bool,
}

struct Running {
    child: Child,
    progress: Progress,
}

pub struct Build {
    pub started: Instant,
    running: Arc<Mutex<Running>>,
    worker: thread::JoinHandle<io::Result<Report>>,
}

impl Build {
    pub fn start(mut cmd: Command) -> io::Result<Self> {
        let started = Instant::now();
        let mut child = cmd
            .arg("--message-format=json")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        let running = Arc::new(Mutex::new(Running {
            child,
            progress: Progress::default(),
        }));
        let state = Arc::clone(&running);
        let worker = thread::spawn(move || {
            // Drain both pipes concurrently. Cargo sends progress to stderr,
            // machine-readable build results to stdout.
            let stderr = thread::spawn(move || {
                let mut bytes = Vec::new();
                err.read_to_end(&mut bytes)?;
                Ok::<_, io::Error>(String::from_utf8_lossy(&bytes).into_owned())
            });
            let result = collect(&cmd, BufReader::new(out), &state);
            let (status, cancelled) = {
                let mut job = state.lock().unwrap();
                if result.is_err() {
                    let _ = job.child.kill();
                }
                (job.child.wait()?, job.progress.cancelled)
            };
            let log = stderr
                .join()
                .map_err(|_| io::Error::other("Cargo log reader stopped"))??;
            let mut report = result?;
            report.log.insert_str(0, &log);
            report.status = if cancelled {
                "Cancelled"
            } else if status.success() {
                "Success"
            } else {
                "Failed"
            }
            .into();
            Ok(report)
        });
        Ok(Self {
            started,
            running,
            worker,
        })
    }

    pub fn progress(&self) -> Progress {
        self.running.lock().unwrap().progress.clone()
    }

    pub fn cancel(&self) -> io::Result<()> {
        let mut job = self.running.lock().unwrap();
        if !job.progress.cancelled && job.child.try_wait()?.is_none() {
            job.child.kill()?;
            job.progress.cancelled = true;
        }
        Ok(())
    }

    pub fn is_finished(&self) -> bool {
        self.worker.is_finished()
    }
    pub fn join(self) -> thread::Result<io::Result<Report>> {
        self.worker.join()
    }
}

fn collect(cmd: &Command, input: impl io::BufRead, state: &Mutex<Running>) -> io::Result<Report> {
    let mut issues = Vec::new();
    let mut executable = None;
    let mut log = String::new();
    for msg in Message::parse_stream(input) {
        let msg = match msg? {
            Message::CompilerArtifact(a) => {
                let stats = &mut state.lock().unwrap().progress;
                stats.last = a.target.name.to_string();
                if a.fresh {
                    stats.fresh += 1;
                } else {
                    stats.built += 1;
                }
                if (a.target.is_bin() || a.target.is_example())
                    && let Some(path) = a.executable
                {
                    executable = Some(path.into_std_path_buf());
                }
                continue;
            }
            Message::CompilerMessage(msg) => msg,
            _ => continue,
        };
        let d = msg.message;
        if !d.spans.is_empty() {
            let stats = &mut state.lock().unwrap().progress;
            match d.level {
                DiagnosticLevel::Error => stats.errors += 1,
                DiagnosticLevel::Warning => stats.warnings += 1,
                _ => {}
            }
        }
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
    Ok(Report {
        issues,
        log,
        executable,
        ..Report::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::Duration};

    #[test]
    fn compilation_reports_real_artifacts_and_warnings() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("status_demo");
        crate::create::Template::Console.create(&root)?;
        fs::write(root.join("src/main.rs"), "fn main() { let unused = 1; }")?;
        let project = Project::load(&root)?;
        let mut cmd = project.command("check")?;
        cmd.env("CARGO_TARGET_DIR", temp.path().join("target"));
        let job = Build::start(cmd)?;
        while !job.is_finished() {
            assert!(job.started.elapsed() < Duration::from_secs(60));
            thread::sleep(Duration::from_millis(10));
        }
        let stats = job.progress();
        let report = job.join().unwrap()?;
        assert_eq!(report.status, "Success");
        assert_eq!(stats.last, "status_demo");
        assert_eq!((stats.built, stats.warnings, stats.errors), (1, 1, 0));
        assert!(report.log.contains("unused"));
        Ok(())
    }
}
