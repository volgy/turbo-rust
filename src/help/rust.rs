// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use super::{Topic, topic};

pub(super) const TOPICS: &[Topic] = &[
    topic(
        "fn main return",
        "Define a function with fn. Write the return type after ->. A final expression without a semicolon supplies the value. A binary starts in main.",
        "fn twice(x: i32) -> i32 {\n    x * 2\n}\nassert_eq!(twice(3), 6);",
        &["let", "Result", "println!"],
    ),
    topic(
        "let mut",
        "Bind a name to a value. Rust usually infers the type. Add mut to allow assignments to the binding.",
        "let step = 2;\nlet mut x: i32 = 10;\nx += step;",
        &["const", "i32", "if"],
    ),
    topic(
        "const static",
        "A constant names a value computed at compile time. A static names a single storage location that lives for the entire program. Specify the type for both.",
        "const WIDTH: usize = 640;\nstatic TITLE: &str = \"Scope\";",
        &["let", "usize", "str"],
    ),
    topic(
        "i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize",
        "Signed integers start with i and unsigned ones with u. The number gives the width in bits. Use usize for lengths and indices. Integer literals default to i32 when unconstrained.",
        "let n: usize = 3;\nlet pixels = vec![0u8; n];",
        &["as", "f64", "Vec"],
    ),
    topic(
        "f32 f64",
        "Floating point values use 32 or 64 bits. Decimal literals default to f64 when unconstrained. Use a suffix to choose a type for a method call.",
        "let radius = 3.5_f64;\nlet area = std::f64::consts::PI\n    * radius * radius;",
        &["as", "TAU", "sin"],
    ),
    topic(
        "sin cos TAU PI",
        "The sine and cosine methods take angles in radians. A full turn is TAU radians, or twice PI. Both f32 and f64 have a consts module.",
        "use std::f64::consts::TAU;\nlet t = TAU / 4.0;\nlet point = (t.cos(), t.sin());",
        &["f64", "as", "circle"],
    ),
    topic(
        "as",
        "Cast a numeric value to another type. A float cast to an integer truncates toward zero. In a use declaration, as gives an import another name.",
        "let x = 2.75_f64 as i32;\nassert_eq!(x, 2);",
        &["i32", "f64", "use"],
    ),
    topic(
        "bool true false if else",
        "An if condition must be a bool. An if expression can supply a value when all branches agree on the type. Use if let for a single pattern.",
        "let x = 5;\nlet sign = if x < 0 { -1 }\n           else { 1 };",
        &["let", "match", "while"],
    ),
    topic(
        "match",
        "Compare a value against patterns in order. The first matching arm supplies the result. Handle every possibility or use _ for the remaining cases.",
        "let n = Some(42);\nlet x = match n {\n    Some(v) => v,\n    None => 0,\n};",
        &["Option", "Result", "enum"],
    ),
    topic(
        "for in",
        "Loop over values from an iterable. The range 0..3 produces 0, 1, 2. Write 0..=3 to include 3. Use a reference to keep ownership of a collection.",
        "for n in 1..=3 {\n    println!(\"{n}\");\n}",
        &["iter", "enumerate", "while"],
    ),
    topic(
        "while loop break continue",
        "A while loop checks its condition before each pass. Use loop to repeat indefinitely. break exits the loop and continue starts the next pass.",
        "let mut x = 0;\nwhile x < 10 {\n    x += 1;\n}",
        &["for", "if", "present"],
    ),
    topic(
        "Option Some None",
        "Option<T> holds a value in Some(T) or represents its absence with None. Use if let for the case you care about, or match for both.",
        "let a = [10, 20];\nif let Some(n) = a.first() {\n    println!(\"{n}\");\n}",
        &["match", "unwrap_or", "Result"],
    ),
    topic(
        "Result Ok Err ?",
        "Result<T, E> holds success in Ok(T) or failure in Err(E). In a function returning Result, ? extracts the success value or returns early with a compatible error.",
        "fn number(s: &str) -> Result<\n    i32, std::num::ParseIntError\n> {\n    let n = s.parse()?;\n    Ok(n)\n}",
        &["match", "Option", "expect"],
    ),
    topic(
        "unwrap expect unwrap_or",
        "Extract a value from Option or Result. On None or Err, unwrap panics and expect panics with your message. Use unwrap_or to supply a fallback.",
        "let n = \"42\".parse::<i32>();\nlet value = n.unwrap_or(0);",
        &["Option", "Result", "?"],
    ),
    topic(
        "String str char to_string push_str",
        "String owns growable UTF-8 text. A &str borrows text. A char is one Unicode scalar value. String lengths count bytes.",
        "let mut s = String::from(\"Hi\");\ns.push_str(\" there\");\ns.push('!');\nlet text: &str = &s;",
        &["format!", "println!", "Vec"],
    ),
    topic(
        "println! print! eprintln! format!",
        "Print formatted text with println! or omit the final newline with print!. Use eprintln! for standard error. format! returns a String. Use {:?} for Debug output.",
        "let n = 7;\nlet s = format!(\"value = {n}\");\nprintln!(\"{s}\");",
        &["String", "Debug", "dbg!"],
    ),
    topic(
        "dbg! assert! assert_eq! panic!",
        "dbg! prints an expression and its value to standard error and returns the value. Assertions panic when their checks fail. panic! reports an unrecoverable error.",
        "let n = dbg!(6 * 7);\nassert_eq!(n, 42);",
        &["Debug", "println!", "Result"],
    ),
    topic(
        "Vec vec! push pop len",
        "A Vec<T> owns a growable sequence of values of one type. push appends a value and pop returns the last value as an Option. len counts the elements.",
        "let mut v = vec![10, 20];\nv.push(30);\nassert_eq!(v.pop(), Some(30));",
        &["iter", "Option", "usize"],
    ),
    topic(
        "iter iter_mut into_iter Iterator enumerate",
        "Use iter to borrow items, iter_mut to edit them, or into_iter to consume an iterable. enumerate pairs each item with an index starting at zero.",
        "let v = [10, 20];\nfor (i, n) in v.iter().enumerate() {\n    println!(\"{i} -> {n}\");\n}",
        &["for", "Vec", "collect"],
    ),
    topic(
        "map filter collect",
        "On iterators, filter keeps matching items and map transforms them. These adapters are lazy. collect drives the iterator and builds a collection of the requested type.",
        "let v: Vec<_> = (0..6)\n    .filter(|n| n % 2 == 0)\n    .map(|n| n * 10)\n    .collect();",
        &["Iterator", "Vec", "for"],
    ),
    topic(
        "struct impl self Self",
        "A struct groups named fields. Define methods inside impl. Self names the implementing type and &self borrows the current instance.",
        "struct Point { x: i32, y: i32 }\nimpl Point {\n    fn sum(&self) -> i32 {\n        self.x + self.y\n    }\n}",
        &["enum", "trait", "derive"],
    ),
    topic(
        "enum",
        "An enum value is one of a fixed set of variants. Each variant can carry different data. Use match to take it apart.",
        "enum Command {\n    Move(i32, i32),\n    Quit,\n}\nlet cmd = Command::Move(8, 12);",
        &["match", "Option", "struct"],
    ),
    topic(
        "trait dyn",
        "A trait describes behavior shared by types. Supply the behavior with impl Trait for Type. A reference such as &dyn Draw can refer to different implementations.",
        "trait Draw {\n    fn draw(&self);\n}\nfn show(d: &dyn Draw) {\n    d.draw();\n}",
        &["impl", "struct", "fn"],
    ),
    topic(
        "derive Debug Clone Copy clone",
        "Ask the compiler to implement common traits for a type. Debug enables {:?} formatting, Clone permits explicit copying, and Copy permits implicit copies on assignment.",
        "#[derive(Debug, Clone, Copy)]\nstruct Size(u32, u32);\nprintln!(\"{:?}\", Size(640, 480));",
        &["trait", "struct", "println!"],
    ),
    topic(
        "mod use pub crate super std",
        "Declare a module with mod and expose items with pub. Bring a path into scope with use. Start a path at crate for the current crate or super for the parent module.",
        "mod math {\n    pub const SCALE: i32 = 2;\n}\nuse math::SCALE;\nassert_eq!(SCALE, 2);",
        &["fn", "as", "bgi"],
    ),
    topic(
        "async await move",
        "Calling an async function creates a future. Inside async code, .await lets that future run to completion. An async move block takes ownership of its captures.",
        "async fn get() -> i32 { 7 }\nlet task = async move {\n    get().await + 1\n};",
        &["fn", "Result"],
    ),
];
