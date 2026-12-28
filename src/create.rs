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
}
pub const TEMPLATES: [Template; 3] = [Template::Console, Template::Graphics, Template::Library];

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
        if self == Self::Graphics {
            toml.push_str(&graphics_dependency(&staged)?);
            fs::write(staged.join("src/main.rs"), GRAPHICS)?;
        }
        toml.push_str("\n[workspace]\n");
        if self == Self::Graphics {
            toml.push_str("exclude = [\"vendor/bgi\"]\n");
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

fn graphics_dependency(root: &Path) -> io::Result<String> {
    // A source checkout can supply a portable copy without a network fetch.
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("bgi");
    if !source.join("Cargo.toml").is_file() {
        return Ok("bgi = { git = \"https://github.com/volgy/turbo-rust.git\", rev = \"1f2c12a8f2b89ffe5629cedeba7fe2b60f03e597\" }\n".into());
    }
    let vendor = root.join("vendor/bgi");
    fs::create_dir_all(vendor.join("src"))?;
    for file in ["Cargo.toml", "src/lib.rs", "LICENSE"] {
        fs::copy(source.join(file), vendor.join(file))?;
    }
    Ok("bgi = { path = \"vendor/bgi\" }\n".into())
}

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
        ] {
            let dest = temp.path().join(name);
            template.create(&dest)?;
            let p = Project::load(&dest)?;
            assert_eq!(p.root, dest.canonicalize()?);
            let target = p.target().unwrap();
            assert_eq!(target.name.replace('_', "-"), name);
            assert_eq!(target.flag, kind);
            assert_eq!(p.targets.len(), 1);
            if template == Template::Graphics {
                assert!(fs::read_to_string(&target.source)?.contains("initgraph()"));
                if Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("bgi/Cargo.toml")
                    .is_file()
                {
                    assert_eq!(
                        fs::read_to_string(dest.join("vendor/bgi/LICENSE"))?,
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
