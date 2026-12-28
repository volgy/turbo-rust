// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! A small, stateful subset of the Borland Graphics Interface.
//!
//! ```no_run
//! use bgi::*;
//!
//! fn main() -> Result<(), Error> {
//!     let mut g = initgraph()?;
//!     g.setcolor(YELLOW);
//!     g.circle(g.getmaxx() / 2, g.getmaxy() / 2, 100);
//!     g.outtextxy(12, 12, "Press a key");
//!     g.getch()?;
//!     Ok(())
//! }
//! ```
//! Coordinates start at the top left. Both endpoints are inclusive.
//! Drawing updates memory. Call `present` once per frame or `getch` for a still image.

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_8X13},
    prelude::*,
    primitives::{Circle, Ellipse, Line, PrimitiveStyle, Rectangle},
    text::{Baseline, Text},
};
pub use minifb::{Error, Key, MouseButton};
use minifb::{MouseMode, Window, WindowOptions};
use std::convert::Infallible;

const WIDTH: usize = 640;
const HEIGHT: usize = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    BLACK,
    BLUE,
    GREEN,
    CYAN,
    RED,
    MAGENTA,
    BROWN,
    LIGHTGRAY,
    DARKGRAY,
    LIGHTBLUE,
    LIGHTGREEN,
    LIGHTCYAN,
    LIGHTRED,
    LIGHTMAGENTA,
    YELLOW,
    WHITE,
}
pub use Color::*;
pub const PALETTE: [Color; 16] = [
    BLACK,
    BLUE,
    GREEN,
    CYAN,
    RED,
    MAGENTA,
    BROWN,
    LIGHTGRAY,
    DARKGRAY,
    LIGHTBLUE,
    LIGHTGREEN,
    LIGHTCYAN,
    LIGHTRED,
    LIGHTMAGENTA,
    YELLOW,
    WHITE,
];
const RGB: [u32; 16] = [
    0x000000, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xaa5500, 0xaaaaaa, 0x555555,
    0x5555ff, 0x55ff55, 0x55ffff, 0xff5555, 0xff55ff, 0xffff55, 0xffffff,
];

impl PixelColor for Color {
    type Raw = ();
}

#[derive(Clone, Copy)]
pub enum FillStyle {
    Empty,
    Solid,
    Line,
    Hatch,
    Slash,
}
pub use FillStyle::{
    Empty as EMPTY_FILL, Hatch as HATCH_FILL, Line as LINE_FILL, Slash as SLASH_FILL,
    Solid as SOLID_FILL,
};

/// Open a 640 by 480 window on the main thread. Dropping it closes graphics mode.
pub fn initgraph() -> Result<Graphics, Error> {
    let mut g = Graphics::canvas();
    let mut window = Window::new(
        "Turbo Rust  •  BGI",
        WIDTH,
        HEIGHT,
        WindowOptions::default(),
    )?;
    window.set_target_fps(60);
    g.window = Some(window);
    Ok(g)
}

pub struct Graphics {
    window: Option<Window>,
    pixels: Vec<Color>,
    frame: Vec<u32>,
    pen: Color,
    background: Color,
    position: Point,
    fill: (FillStyle, Color),
}

impl Graphics {
    fn canvas() -> Self {
        Self {
            window: None,
            pixels: vec![BLACK; WIDTH * HEIGHT],
            frame: vec![0; WIDTH * HEIGHT],
            pen: WHITE,
            background: BLACK,
            position: Point::zero(),
            fill: (SOLID_FILL, WHITE),
        }
    }

    /// Display one frame, process input, and report whether the window is still open.
    pub fn present(&mut self) -> Result<bool, Error> {
        let Some(window) = &mut self.window else {
            return Ok(false);
        };
        for (dest, &color) in self.frame.iter_mut().zip(&self.pixels) {
            *dest = RGB[color as usize];
        }
        window.update_with_buffer(&self.frame, WIDTH, HEIGHT)?;
        Ok(window.is_open())
    }

    pub fn is_key_down(&self, key: Key) -> bool {
        self.window.as_ref().is_some_and(|w| w.is_key_down(key))
    }

    /// Pixel under the pointer after the last frame, or None outside the canvas.
    pub fn mouse_position(&self) -> Option<(i32, i32)> {
        let (x, y) = self.window.as_ref()?.get_mouse_pos(MouseMode::Discard)?;
        Some((x as i32, y as i32))
    }

    pub fn is_mouse_down(&self, button: MouseButton) -> bool {
        self.window
            .as_ref()
            .is_some_and(|w| w.get_mouse_down(button))
    }

    /// Present the drawing and wait for a key, or return None if closed.
    pub fn getch(&mut self) -> Result<Option<Key>, Error> {
        while self.present()? {
            if let Some(&key) = self.window.as_ref().unwrap().get_keys().first() {
                return Ok(Some(key));
            }
        }
        Ok(None)
    }

    pub fn closegraph(self) {}
    pub fn getmaxx(&self) -> i32 {
        WIDTH as i32 - 1
    }
    pub fn getmaxy(&self) -> i32 {
        HEIGHT as i32 - 1
    }
    pub fn getmaxcolor(&self) -> Color {
        WHITE
    }
    pub fn getcolor(&self) -> Color {
        self.pen
    }
    pub fn setcolor(&mut self, color: Color) {
        self.pen = color;
    }
    pub fn getbkcolor(&self) -> Color {
        self.background
    }
    pub fn setbkcolor(&mut self, color: Color) {
        self.background = color;
    }
    pub fn cleardevice(&mut self) {
        self.pixels.fill(self.background);
        self.moveto(0, 0);
    }
    pub fn getx(&self) -> i32 {
        self.position.x
    }
    pub fn gety(&self) -> i32 {
        self.position.y
    }
    pub fn moveto(&mut self, x: i32, y: i32) {
        self.position = Point::new(x, y);
    }
    pub fn lineto(&mut self, x: i32, y: i32) {
        self.line(self.getx(), self.gety(), x, y);
        self.moveto(x, y);
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if (0..WIDTH).contains(&(x as usize)) && (0..HEIGHT).contains(&(y as usize)) {
            Some(y as usize * WIDTH + x as usize)
        } else {
            None
        }
    }
    pub fn putpixel(&mut self, x: i32, y: i32, color: Color) {
        if let Some(i) = self.index(x, y) {
            self.pixels[i] = color;
        }
    }
    pub fn getpixel(&self, x: i32, y: i32) -> Option<Color> {
        self.index(x, y).map(|i| self.pixels[i])
    }

    fn stroke(&self) -> PrimitiveStyle<Color> {
        PrimitiveStyle::with_stroke(self.pen, 1)
    }
    pub fn line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        Line::new(Point::new(x1, y1), Point::new(x2, y2))
            .into_styled(self.stroke())
            .draw(self)
            .unwrap();
    }
    pub fn rectangle(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        Rectangle::with_corners(Point::new(left, top), Point::new(right, bottom))
            .into_styled(self.stroke())
            .draw(self)
            .unwrap();
    }
    pub fn circle(&mut self, x: i32, y: i32, radius: i32) {
        if radius < 0 {
            return;
        }
        Circle::with_center(Point::new(x, y), radius as u32 * 2 + 1)
            .into_styled(self.stroke())
            .draw(self)
            .unwrap();
    }

    pub fn setfillstyle(&mut self, style: FillStyle, color: Color) {
        self.fill = (style, color);
    }
    fn fill_points(&mut self, points: impl Iterator<Item = Point>) {
        for Point { x, y } in points {
            let ink = match self.fill.0 {
                EMPTY_FILL => false,
                SOLID_FILL => true,
                LINE_FILL => y & 3 == 0,
                HATCH_FILL => x & 7 == 0 || y & 7 == 0,
                SLASH_FILL => (x + y) & 3 == 0,
            };
            self.putpixel(x, y, if ink { self.fill.1 } else { self.background });
        }
    }
    pub fn bar(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        let rect = Rectangle::with_corners(Point::new(left, top), Point::new(right, bottom));
        self.fill_points(rect.intersection(&self.bounding_box()).points());
    }
    pub fn fillellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32) {
        if rx < 0 || ry < 0 {
            return;
        }
        let ellipse = Ellipse::with_center(
            Point::new(x, y),
            Size::new(rx as u32 * 2 + 1, ry as u32 * 2 + 1),
        );
        self.fill_points(ellipse.points());
        ellipse.into_styled(self.stroke()).draw(self).unwrap();
    }
    pub fn outtextxy(&mut self, x: i32, y: i32, text: &str) {
        Text::with_baseline(
            text,
            Point::new(x, y),
            MonoTextStyle::new(&FONT_8X13, self.pen),
            Baseline::Top,
        )
        .draw(self)
        .unwrap();
    }
}

impl OriginDimensions for Graphics {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Graphics {
    type Color = Color;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Color>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, c) in pixels {
            self.putpixel(p.x, p.y, c);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_and_pen_state() {
        let mut g = Graphics::canvas();
        g.setcolor(YELLOW);
        g.moveto(-4, 3);
        g.lineto(6, 3);
        assert_eq!(g.getpixel(-1, 3), None);
        assert_eq!(g.getpixel(0, 3), Some(YELLOW));
        assert_eq!(g.getpixel(6, 3), Some(YELLOW));
        assert_eq!(g.getpixel(639, 2), Some(BLACK));
        g.setfillstyle(SOLID_FILL, RED);
        g.bar(1, 1, 3, 3);
        assert_eq!(g.getpixel(3, 3), Some(RED));
        assert_eq!((g.getx(), g.gety()), (6, 3));
        g.setbkcolor(BLUE);
        g.cleardevice();
        assert_eq!(g.getpixel(g.getmaxx(), g.getmaxy()), Some(BLUE));
        assert_eq!((g.getx(), g.gety()), (0, 0));
    }
}
