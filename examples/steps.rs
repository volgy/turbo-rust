// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

// Set a breakpoint on "let first" and choose Debug > Run/Continue.
// F7 steps into double. Shift+F8 returns to main. F8 steps over a call.
fn double(value: i32) -> i32 {
    value * 2
}

fn main() {
    let start = 5;
    let first = double(start);
    let second = double(first);
    println!("Result = {second}");
}
