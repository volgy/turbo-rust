// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

// Change these frequencies, then press Ctrl+F9.
use bgi::*;
use std::f64::consts::TAU;

fn main() -> Result<(), Error> {
    let mut g = initgraph()?;
    let (a, b) = (3.0, 4.0);

    g.setcolor(LIGHTCYAN);
    g.rectangle(8, 8, 631, 471);
    g.outtextxy(24, 19, "TURBO RUST   /   X-Y OSCILLOSCOPE");
    g.setcolor(YELLOW);
    g.outtextxy(504, 19, "640 x 480  VGA");

    g.setcolor(DARKGRAY);
    for i in -4..=4 {
        g.line(320 + 64 * i, 48, 320 + 64 * i, 432);
        g.line(64, 240 + 48 * i, 576, 240 + 48 * i);
    }
    g.setcolor(CYAN);
    g.line(64, 240, 576, 240);
    g.line(320, 48, 320, 432);
    g.rectangle(64, 48, 576, 432);

    g.setcolor(LIGHTGREEN);
    for i in 0..=1440 {
        let t = TAU * i as f64 / 1440.0;
        let x = 320 + (232.0 * (a * t + 0.6).sin()) as i32;
        let y = 240 - (172.0 * (b * t).sin()) as i32;
        if i == 0 {
            g.moveto(x, y);
        } else {
            g.lineto(x, y);
        }
    }

    for (i, color) in PALETTE.into_iter().enumerate() {
        let x = 24 + i as i32 * 16;
        g.setfillstyle(SOLID_FILL, color);
        g.bar(x, 447, x + 13, 457);
    }
    g.setcolor(WHITE);
    g.outtextxy(424, 446, "Press any key to return");
    g.getch()?;
    Ok(())
}
