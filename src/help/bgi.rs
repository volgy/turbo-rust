// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use super::{Topic, topic};

pub(super) const TOPICS: &[Topic] = &[
    topic(
        "bgi initgraph Graphics",
        "Open a 640 by 480 graphics window on the main thread. The origin is at the top left. Draw in memory, then display the result.",
        "use bgi::*;\nlet mut g = initgraph()?;\ng.circle(320, 240, 100);\ng.getch()?;",
        &["circle", "getch", "present"],
    ),
    topic(
        "Error",
        "In BGI, a window operation can fail with a minifb error. Return Result<(), bgi::Error> from main and use ? to pass failures to the caller.",
        "fn draw() -> Result<(), bgi::Error> {\n    let mut g = bgi::initgraph()?;\n    g.getch()?;\n    Ok(())\n}",
        &["initgraph", "Result", "?"],
    ),
    topic(
        "present",
        "Show one frame and process input. The result is false when the window closes. Draw the next frame inside the loop.",
        "while g.present()? {\n    g.cleardevice();\n    g.circle(320, 240, 100);\n}",
        &["getch", "is_key_down", "initgraph"],
    ),
    topic(
        "getch",
        "BGI shows the drawing and waits for a key. The result after ? is Some(key) or None if the window closed. In Crt, getch reads a KeyCode without echo.",
        "g.outtextxy(8, 8, \"Ready\");\nlet key = g.getch()?;",
        &["present", "Key", "Option", "getche"],
    ),
    topic(
        "closegraph",
        "Consume the graphics context to close the window now. Dropping it at the end of its scope also closes the window.",
        "g.getch()?;\ng.closegraph();",
        &["initgraph", "getch"],
    ),
    topic(
        "Key is_key_down",
        "Check whether a key is held down. Update input with present each frame. Escape leaves this loop.",
        "while g.present()? {\n    if g.is_key_down(Key::Escape) {\n        break;\n    }\n}",
        &["present", "getch"],
    ),
    topic(
        "mouse_position",
        "Read pixel coordinates after present. The pointer can be outside the canvas, so use if let to handle Some((x, y)).",
        "if let Some((x, y)) =\n    g.mouse_position() {\n    g.putpixel(x, y, YELLOW);\n}",
        &["is_mouse_down", "present", "Option"],
    ),
    topic(
        "is_mouse_down MouseButton",
        "Check a mouse button after present. Combine the button state with mouse_position to follow a drag.",
        "let left = MouseButton::Left;\nif g.is_mouse_down(left) {\n    g.cleardevice();\n}",
        &["mouse_position", "present"],
    ),
    topic(
        "getmaxx getmaxy",
        "Return the last valid coordinate. X increases to the right from 0 to 639. Y increases downwards from 0 to 479.",
        "let x = g.getmaxx();\nlet y = g.getmaxy();\ng.rectangle(0, 0, x, y);",
        &["rectangle", "getpixel"],
    ),
    topic(
        "Color PALETTE getmaxcolor BLACK BLUE GREEN CYAN RED MAGENTA BROWN LIGHTGRAY DARKGRAY LIGHTBLUE LIGHTGREEN LIGHTCYAN LIGHTRED LIGHTMAGENTA YELLOW WHITE",
        "BGI and Crt each define 16 colors in PALETTE from BLACK to WHITE. Use setcolor in BGI or textcolor in Crt. BGI getmaxcolor returns WHITE.",
        "g.setcolor(PALETTE[14]);\nassert_eq!(g.getcolor(), YELLOW);",
        &["setcolor", "textcolor"],
    ),
    topic(
        "setcolor getcolor",
        "Set or read the pen color for lines, outlines and text. Filled areas have a separate color.",
        "let old = g.getcolor();\ng.setcolor(LIGHTCYAN);\ng.circle(320, 240, 60);\ng.setcolor(old);",
        &["PALETTE", "setfillstyle", "circle"],
    ),
    topic(
        "setbkcolor getbkcolor cleardevice",
        "Set or read the background color. Clear the canvas to apply it everywhere and reset the pen position to (0, 0).",
        "g.setbkcolor(BLUE);\ng.cleardevice();\ng.setcolor(YELLOW);",
        &["PALETTE", "setcolor", "getch"],
    ),
    topic(
        "getx gety moveto lineto",
        "Move the pen without drawing using moveto. Draw from there to a new point with lineto. Read the current point with getx and gety.",
        "g.moveto(8, 8);\ng.lineto(80, 40);\ng.lineto(8, 72);",
        &["line", "setcolor"],
    ),
    topic(
        "putpixel getpixel",
        "Write a single pixel in an explicit color, or read it back as an Option<Color>. Coordinates outside the canvas give None on read and are ignored on write.",
        "g.putpixel(12, 8, YELLOW);\nlet c = g.getpixel(12, 8);\nassert_eq!(c, Some(YELLOW));",
        &["getmaxx", "PALETTE", "Option"],
    ),
    topic(
        "line",
        "Draw from (x1, y1) to (x2, y2) in the pen color, including both endpoints. The pen stays at its previous position.",
        "g.setcolor(CYAN);\ng.line(0, 0, 639, 479);",
        &["lineto", "setcolor", "rectangle"],
    ),
    topic(
        "rectangle",
        "Outline a box using its left, top, right and bottom coordinates. Both corners are included. Use bar for a filled box.",
        "g.rectangle(8, 8, 631, 471);",
        &["bar", "line", "setcolor"],
    ),
    topic(
        "circle",
        "Draw an outline in the current pen color. The arguments are center x, center y and radius in pixels. Use equal radii with fillellipse to fill a circle.",
        "g.setcolor(YELLOW);\ng.circle(320, 240, 100);\ng.getch()?;",
        &["setcolor", "fillellipse", "getch"],
    ),
    topic(
        "setfillstyle FillStyle EMPTY_FILL SOLID_FILL LINE_FILL HATCH_FILL SLASH_FILL",
        "Choose the pattern and color for bar, fillpoly, floodfill and fillellipse. Gaps use the background color. EMPTY_FILL paints just the background.",
        "g.setfillstyle(HATCH_FILL, GREEN);\ng.bar(10, 10, 90, 60);",
        &["bar", "fillellipse", "PALETTE"],
    ),
    topic(
        "bar",
        "Fill a rectangle with the current pattern. The arguments are left, top, right and bottom. Add an outline with rectangle.",
        "g.setfillstyle(SOLID_FILL, RED);\ng.bar(10, 10, 90, 60);",
        &["setfillstyle", "rectangle"],
    ),
    topic(
        "fillellipse",
        "Fill an ellipse using its center and horizontal and vertical radii. The pen color sets the outline. Equal radii make a filled circle.",
        "g.setfillstyle(SOLID_FILL, CYAN);\ng.fillellipse(320, 240, 90, 45);",
        &["setfillstyle", "setcolor", "circle"],
    ),
    topic(
        "arc ellipse",
        "Draw a circular or elliptical arc. Angles start at the right and increase counterclockwise in degrees. Use 0 to 360 for a full ellipse.",
        "g.arc(80, 80, 0, 180, 40);\ng.ellipse(80, 80, 0, 360, 60, 20);",
        &["circle", "fillellipse"],
    ),
    topic(
        "drawpoly fillpoly",
        "Pass a slice of (x, y) points. drawpoly joins them in order. Repeat the first point to close it. fillpoly automatically closes, fills and outlines the polygon.",
        "let tip = [(8,8),(50,24),(8,40)];\ng.setfillstyle(SOLID_FILL, RED);\ng.fillpoly(&tip);",
        &["line", "setfillstyle", "floodfill"],
    ),
    topic(
        "floodfill",
        "Fill outward from a point until reaching the specified border color or the screen edge. The border must be closed to contain the fill.",
        "g.setcolor(WHITE);\ng.circle(80, 80, 50);\ng.setfillstyle(HATCH_FILL, RED);\ng.floodfill(80, 80, WHITE);",
        &["setfillstyle", "circle", "bar"],
    ),
    topic(
        "outtextxy",
        "Draw text at (x, y) using the pen color and an 8 by 13 bitmap font. The coordinates specify the top left of the text.",
        "g.setcolor(WHITE);\ng.outtextxy(12, 8, \"Hello!\");",
        &["setcolor", "format!", "getch"],
    ),
];
