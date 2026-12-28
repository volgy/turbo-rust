// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

// VGA tachometer. Hold Up to accelerate, release to slow down.
use bgi::*;
use std::time::Instant;

fn polar(degrees: f64, radius: f64) -> (i32, i32) {
    let (s, c) = degrees.to_radians().sin_cos();
    (
        320 + (radius * c).round() as i32,
        246 - (radius * s).round() as i32,
    )
}

fn draw(g: &mut Graphics, rpm: f64) {
    g.cleardevice();
    g.setcolor(LIGHTCYAN);
    g.rectangle(9, 9, 630, 470);
    g.outtextxy(24, 20, "TURBO RUST  /  BGI");
    g.outtextxy(478, 20, "VGA   640 x 480");
    g.setcolor(DARKGRAY);
    g.ellipse(320, 246, 0, 360, 204, 204);
    for radius in 184..=189 {
        g.setcolor(CYAN);
        g.arc(320, 246, 0, 216, radius);
        g.setcolor(LIGHTRED);
        g.arc(320, 246, 306, 360, radius);
    }
    for mark in 0..=45 {
        let angle = 216.0 - 6.0 * mark as f64;
        let major = mark % 5 == 0;
        let a = polar(angle, 179.0);
        let b = polar(angle, if major { 158.0 } else { 171.0 });
        g.setcolor(if mark >= 36 { LIGHTRED } else { WHITE });
        g.drawpoly(&[a, b]);
        if major {
            let (x, y) = polar(angle, 143.0);
            g.outtextxy(x - 4, y - 6, &(mark / 5).to_string());
        }
    }
    g.setcolor(LIGHTGRAY);
    g.outtextxy(280, 165, "RPM x 1000");
    let angle = 216.0 - 0.03 * rpm;
    g.setcolor(YELLOW);
    g.setfillstyle(SOLID_FILL, LIGHTRED);
    g.fillpoly(&[
        polar(angle, 153.0),
        polar(angle + 105.0, 9.0),
        polar(angle + 180.0, 35.0),
        polar(angle - 105.0, 9.0),
    ]);
    g.setfillstyle(SOLID_FILL, DARKGRAY);
    g.fillellipse(320, 246, 13, 13);
    g.setcolor(if rpm >= 7200.0 { LIGHTRED } else { LIGHTGREEN });
    g.rectangle(264, 328, 376, 360);
    g.setfillstyle(SOLID_FILL, BLUE);
    g.floodfill(320, 344, g.getcolor());
    g.outtextxy(288, 338, &format!("{rpm:04.0} RPM"));
    g.setcolor(WHITE);
    g.outtextxy(24, 445, "Up  Accelerate");
    g.outtextxy(546, 445, "Esc  Exit");
}

fn main() -> Result<(), Error> {
    let mut g = initgraph()?;
    let mut rpm: f64 = 3200.0;
    let mut last = Instant::now();
    loop {
        draw(&mut g, rpm);
        if !g.present()? || g.is_key_down(Key::Escape) {
            break;
        }
        let dt = last.elapsed().as_secs_f64().min(0.1);
        last = Instant::now();
        let target = if g.is_key_down(Key::Up) {
            8800.0
        } else {
            800.0
        };
        rpm += (target - rpm) * (1.0 - (-1.7 * dt).exp());
    }
    Ok(())
}
