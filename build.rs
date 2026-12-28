// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

// Workspace builds carry their companion crates, even when the executable
// moves. Cargo omits the sibling packages from a standalone .crate archive.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(bundled_libraries)");
    for name in ["bgi", "crt"] {
        let path = format!("{name}/Cargo.toml");
        println!("cargo::rerun-if-changed={path}");
        if !std::path::Path::new(&path).is_file() {
            return;
        }
    }
    println!("cargo::rustc-cfg=bundled_libraries");
}
