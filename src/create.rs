// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use crate::project::Project;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Template {
    Console,
    Graphics,
    Library,
    Crt,
}
pub const TEMPLATES: [Template; 4] = [
    Template::Console,
    Template::Graphics,
    Template::Library,
    Template::Crt,
];

pub struct Setup {
    pub directory: PathBuf,
    pub name: String,
    pub template: usize,
    pub error: Option<String>,
}

impl Setup {
    pub fn destination(&self) -> io::Result<PathBuf> {
        let path = Path::new(self.name.trim());
        if path.file_name().is_none() || path == Path::new("~") {
            return Err(io::Error::other("Enter a new project name"));
        }
        if let Ok(rest) = path.strip_prefix("~")
            && let Some(home) = env::home_dir()
        {
            return Ok(home.join(rest));
        }
        Ok(self.directory.join(path))
    }
}

impl Template {
    pub fn label(self) -> &'static str {
        match self {
            Self::Console => "Console application",
            Self::Graphics => "BGI graphics application",
            Self::Library => "Rust library",
            Self::Crt => "Crt text application",
        }
    }

    pub fn create(self, path: &Path) -> io::Result<()> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| io::Error::other("Invalid project name"))?;
        if path.try_exists()? {
            return Err(io::Error::other(
                "Destination already exists. Choose a new folder.",
            ));
        }
        let parent = path.parent().unwrap();
        if !parent.is_dir() {
            return Err(io::Error::other("Choose an existing parent directory"));
        }
        // Isolate cargo new so it can never add a member to the user's workspace.
        let scratch = tempfile::tempdir_in(parent)?;
        fs::write(
            scratch.path().join("Cargo.toml"),
            "[workspace]\nresolver = \"3\"\n",
        )?;
        let staged = scratch.path().join("project");
        let result = Command::new("cargo")
            .current_dir(scratch.path())
            .args([
                "new",
                "--vcs",
                "none",
                "--edition",
                "2024",
                "--name",
                name,
                if self == Self::Library {
                    "--lib"
                } else {
                    "--bin"
                },
                "project",
            ])
            .output()?;
        if !result.status.success() {
            return Err(io::Error::other(
                String::from_utf8_lossy(&result.stderr).trim().to_string(),
            ));
        }
        let manifest = staged.join("Cargo.toml");
        let mut toml = fs::read_to_string(&manifest)?;
        let starter = match self {
            Self::Graphics => Some(("bgi", GRAPHICS)),
            Self::Crt => Some(("crt", CRT)),
            _ => None,
        };
        if let Some((name, program)) = starter {
            toml.push_str(&dependency(&staged, name)?);
            fs::write(staged.join("src/main.rs"), program)?;
        }
        toml.push_str("\n[workspace]\n");
        if let Some((name, _)) = starter {
            toml.push_str(&format!("exclude = [\"vendor/{name}\"]\n"));
        }
        fs::write(manifest, toml)?;
        fs::write(staged.join(".gitignore"), "/target\n")?;
        Project::load(&staged)?;
        // Reserve a new directory exclusively. Never replace an existing project.
        fs::create_dir(path)?;
        for entry in fs::read_dir(staged)? {
            let entry = entry?;
            fs::rename(entry.path(), path.join(entry.file_name()))?;
        }
        Ok(())
    }
}

#[cfg(bundled_libraries)]
fn dependency(root: &Path, name: &str) -> io::Result<String> {
    let (manifest, source) = match name {
        "bgi" => (
            include_str!("../bgi/Cargo.toml"),
            include_str!("../bgi/src/lib.rs"),
        ),
        "crt" => (
            include_str!("../crt/Cargo.toml"),
            include_str!("../crt/src/lib.rs"),
        ),
        _ => return Err(io::Error::other("Unknown library")),
    };
    let vendor = root.join("vendor").join(name);
    fs::create_dir_all(vendor.join("src"))?;
    fs::write(vendor.join("Cargo.toml"), manifest)?;
    fs::write(vendor.join("src/lib.rs"), source)?;
    fs::write(vendor.join("LICENSE"), include_str!("../LICENSE"))?;
    Ok(format!("{name} = {{ path = \"vendor/{name}\" }}\n"))
}

#[cfg(not(bundled_libraries))]
fn dependency(_root: &Path, name: &str) -> io::Result<String> {
    const REV: &str = "e55701e868b7b3264376f433394aff1a7330d4bb";
    Ok(format!(
        "{name} = {{ git = \"https://github.com/volgy/turbo-rust.git\", rev = \"{REV}\" }}\n"
    ))
}

const CRT: &str = r#"use crt::*;

fn main() -> std::io::Result<()> {
    let mut screen = initcrt()?;
    screen.textbackground(BLUE)?;
    screen.clrscr()?;
    screen.textcolor(YELLOW)?;
    screen.gotoxy(3, 2)?;
    screen.write("Hello, Turbo Rust!")?;
    screen.gotoxy(3, 4)?;
    screen.textcolor(WHITE)?;
    screen.write("Press Esc to exit")?;
    while screen.readkey()? != KeyCode::Esc {}
    Ok(())
}
"#;

const GRAPHICS: &str = r#"use bgi::*;

fn main() -> Result<(), Error> {
    let mut g = initgraph()?;
    g.setbkcolor(BLUE);
    g.cleardevice();
    g.setcolor(YELLOW);
    g.circle(320, 240, 100);
    g.outtextxy(240, 380, "Press a key to exit");
    g.getch()?;
    Ok(())
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_independent_and_never_replace_existing_files() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let outer = temp.path().join("Cargo.toml");
        fs::write(&outer, "[workspace]\n")?;
        for (template, name, kind) in [
            (Template::Console, "my-console", "--bin"),
            (Template::Library, "my-library", "--lib"),
            (Template::Graphics, "my-graphics", "--bin"),
            (Template::Crt, "my-crt", "--bin"),
        ] {
            let dest = temp.path().join(name);
            template.create(&dest)?;
            let p = Project::load(&dest)?;
            assert_eq!(p.root, dest.canonicalize()?);
            let target = p.target().unwrap();
            assert_eq!(target.name.replace('_', "-"), name);
            assert_eq!(target.flag, kind);
            assert_eq!(p.targets.len(), 1);
            if let Some((library, init)) = match template {
                Template::Graphics => Some(("bgi", "initgraph()")),
                Template::Crt => Some(("crt", "initcrt()")),
                _ => None,
            } {
                assert!(fs::read_to_string(&target.source)?.contains(init));
                if cfg!(bundled_libraries) {
                    assert!(
                        dest.join("vendor")
                            .join(library)
                            .join("src/lib.rs")
                            .is_file()
                    );
                    assert_eq!(
                        fs::read_to_string(dest.join("vendor").join(library).join("LICENSE"))?,
                        include_str!("../LICENSE")
                    );
                } else {
                    assert!(fs::read_to_string(dest.join("Cargo.toml"))?.contains("rev = "));
                }
            }
            fs::write(&target.source, "// edited")?;
            assert!(template.create(&dest).is_err());
            assert_eq!(fs::read_to_string(&target.source)?, "// edited");
            assert_eq!(fs::read_to_string(&outer)?, "[workspace]\n");
        }
        let invalid = temp.path().join("invalid name");
        assert!(Template::Console.create(&invalid).is_err());
        assert!(!invalid.exists());
        Ok(())
    }
}
