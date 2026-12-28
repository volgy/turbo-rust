// Turbo Rust  •  Boost calculator

fn boost(rpm: i32) -> i32 {
    let gain = 2;
    rpm * gain
}

fn main() {
    let rpm = 3200;
    let redline = 7200;
    let speed = boost(rpm);
    let spare = redline - speed;

    println!("Turbo Rust  |  {speed} RPM  |  {spare} to redline");
}

// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only
