// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

// Drag to draw a continuous stroke. Releasing the mouse lifts the pen.
use bgi::*;

fn main() -> Result<(), Error> {
    let mut g = initgraph()?;
    let mut drawing = false;

    while g.present()? && !g.is_key_down(Key::Escape) {
        if g.is_key_down(Key::Space) {
            g.cleardevice();
            drawing = false;
        }
        g.setcolor(LIGHTCYAN);
        g.outtextxy(10, 8, "Drag to draw    Space to clear    Esc to quit");
        g.line(0, 28, g.getmaxx(), 28);

        if let Some((x, y)) = g.mouse_position()
            && y > 28
            && g.is_mouse_down(MouseButton::Left)
        {
            g.setcolor(YELLOW);
            if !drawing {
                g.moveto(x, y);
            }
            g.lineto(x, y);
            drawing = true;
        } else {
            drawing = false;
        }
    }
    Ok(())
}
