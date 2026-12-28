// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

// Change the greeting and press Ctrl+F9 to run.
// Try removing a quote, then press F9 to see the error.

fn main() {
    let greeting = "Hello from Turbo Rust!";
    for n in 1..=3 {
        println!("{n}. {greeting}");
    }
}
