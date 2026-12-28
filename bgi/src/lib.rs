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

    /// Angles run counterclockwise in degrees from three o'clock.
    pub fn arc(&mut self, x: i32, y: i32, start: i32, end: i32, radius: i32) {
        self.ellipse(x, y, start, end, radius, radius);
    }

    /// Draw an elliptical arc. Use 0 to 360 for the full outline.
    pub fn ellipse(&mut self, x: i32, y: i32, start: i32, end: i32, rx: i32, ry: i32) {
        if rx < 0 || ry < 0 {
            return;
        }
        let delta = i64::from(end) - i64::from(start);
        let sweep = if delta.abs() >= 360 {
            360
        } else {
            delta.rem_euclid(360)
        };
        let start = f64::from(start.rem_euclid(360)).to_radians();
        let sweep = (sweep as f64).to_radians();
        // Sample both axes of the visible canvas so even long thin arcs are
        // connected. Parameter angles refer to the unscaled unit circle.
        let mut plot = |angle: f64| {
            let (s, c) = angle.sin_cos();
            self.putpixel(
                (x as f64 + c * rx as f64).round() as i32,
                (y as f64 - s * ry as f64).round() as i32,
                self.pen,
            );
        };
        plot(start);
        plot(start + sweep);
        let within = |a: f64| (a - start).rem_euclid(std::f64::consts::TAU) <= sweep;
        for col in 0..WIDTH {
            let cos = (col as f64 - x as f64) / rx as f64;
            if cos.abs() <= 1.0 {
                let a = cos.acos();
                for angle in [a, -a] {
                    if within(angle) {
                        plot(angle);
                    }
                }
            }
        }
        for row in 0..HEIGHT {
            let sin = (y as f64 - row as f64) / ry as f64;
            if sin.abs() <= 1.0 {
                let a = sin.asin();
                for angle in [a, std::f64::consts::PI - a] {
                    if within(angle) {
                        plot(angle);
                    }
                }
            }
        }
    }

    /// Join consecutive points. Repeat the first point at the end to close the path.
    pub fn drawpoly(&mut self, points: &[(i32, i32)]) {
        for &[(x1, y1), (x2, y2)] in points.array_windows() {
            self.line(x1, y1, x2, y2);
        }
    }

    /// Fill a polygon using the even-odd rule, closing and outlining it automatically.
    pub fn fillpoly(&mut self, points: &[(i32, i32)]) {
        if points.len() < 3 {
            return;
        }
        let mut intersections = Vec::new();
        for y in 0..HEIGHT as i32 {
            intersections.clear();
            let mut prev = points[points.len() - 1];
            for &(x2, y2) in points {
                let (x1, y1) = prev;
                prev = (x2, y2);
                // Count the lower endpoint of each range exactly once.
                if (y1 <= y) != (y2 <= y) {
                    let t = (y as f64 - y1 as f64) / (y2 as f64 - y1 as f64);
                    intersections.push(x1 as f64 + t * (x2 as f64 - x1 as f64));
                }
            }
            intersections.sort_unstable_by(f64::total_cmp);
            for pair in intersections.as_chunks::<2>().0 {
                let left = (pair[0].ceil() as i32).max(0);
                let right = (pair[1].floor() as i32).min(self.getmaxx());
                self.fill_points((left..=right).map(|x| Point::new(x, y)));
            }
        }
        self.drawpoly(points);
        let (x, y) = points[points.len() - 1];
        self.line(x, y, points[0].0, points[0].1);
    }

    /// Fill four-connected pixels until the border color or the canvas edge.
    pub fn floodfill(&mut self, x: i32, y: i32, border: Color) {
        let Some(seed) = self.index(x, y) else { return };
        if self.pixels[seed] == border {
            return;
        }
        // Fill patterns may reproduce existing pixels, including the background.
        // Track visits independently of pixel color.
        let mut seen = vec![false; self.pixels.len()];
        seen[seed] = true;
        let mut todo = vec![Point::new(x, y)];
        while let Some(point @ Point { x, y }) = todo.pop() {
            self.fill_points(std::iter::once(point));
            for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                if let Some(i) = self.index(nx, ny)
                    && !seen[i]
                    && self.pixels[i] != border
                {
                    seen[i] = true;
                    todo.push(Point::new(nx, ny));
                }
            }
        }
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

    #[test]
    fn arcs_run_counterclockwise_and_wrap_through_zero() {
        let mut g = Graphics::canvas();
        g.arc(20, 20, 270, 90, 10);
        for p in [(30, 20), (20, 10), (20, 30)] {
            assert_eq!(g.getpixel(p.0, p.1), Some(WHITE));
        }
        assert_eq!(g.getpixel(10, 20), Some(BLACK));
        g.ellipse(100, 100, 0, 360, 50, 25);
        g.setfillstyle(SOLID_FILL, LIGHTGREEN);
        g.floodfill(100, 100, WHITE);
        assert_eq!(g.getpixel(100, 100), Some(LIGHTGREEN));
        assert_eq!(g.getpixel(150, 100), Some(WHITE));
        assert_eq!(g.getpixel(100, 75), Some(WHITE));
        assert_eq!(g.getpixel(101, 50), Some(BLACK));
    }

    #[test]
    fn drawpoly_is_open_and_fillpoly_closes_concave_paths() {
        let mut g = Graphics::canvas();
        let path = [(2, 2), (18, 2), (18, 8), (9, 8), (9, 16), (2, 16)];
        g.moveto(5, 3);
        g.drawpoly(&path);
        assert_eq!(g.getpixel(2, 5), Some(BLACK));
        g.setfillstyle(SOLID_FILL, BLUE);
        g.fillpoly(&path);
        assert_eq!(g.getpixel(2, 5), Some(WHITE));
        assert_eq!(g.getpixel(4, 14), Some(BLUE));
        assert_eq!(g.getpixel(12, 14), Some(BLACK));
        assert_eq!((g.getx(), g.gety()), (5, 3));
    }

    #[test]
    fn fill_respects_pattern_and_crosses_non_border_colors() {
        let mut g = Graphics::canvas();
        g.rectangle(2, 2, 25, 25);
        g.putpixel(8, 9, RED);
        g.setfillstyle(HATCH_FILL, CYAN);
        g.floodfill(3, 3, WHITE);
        assert_eq!(g.getpixel(8, 9), Some(CYAN));
        assert_eq!(g.getpixel(3, 3), Some(BLACK));
        assert_eq!(g.getpixel(2, 8), Some(WHITE));
        assert_eq!(g.getpixel(1, 8), Some(BLACK));
        g.floodfill(-1, -1, WHITE);
        g.floodfill(2, 2, WHITE);
        assert_eq!(g.getpixel(2, 2), Some(WHITE));
    }
}
