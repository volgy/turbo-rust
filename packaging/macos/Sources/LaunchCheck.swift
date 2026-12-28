// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

import AppKit
import SwiftTerm

// Exercise the packaged app from a read-only DMG without UI automation or
// modifying the user's projects. Only the isolated test workspace can be saved.
@MainActor
final class LaunchCheck {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    private var confirmed = false
    private var source: URL { directory.appendingPathComponent("src/main.rs") }

    func prepare() throws {
        try FileManager.default.createDirectory(at: source.deletingLastPathComponent(), withIntermediateDirectories: true)
        try "[package]\nname='launch_check'\nversion='0.1.0'\n[workspace]\n"
            .write(to: directory.appendingPathComponent("Cargo.toml"), atomically: true, encoding: .utf8)
        try "fn main() {}\n".write(to: source, atomically: true, encoding: .utf8)
    }

    func run(_ terminal: TerminalView, _ window: NSWindow) {
        Task {
            @MainActor func expect(_ text: String) async {
                for _ in 0..<300 {
                    if String(decoding: terminal.getBufferAsData(), as: UTF8.self).contains(text) { return }
                    try? await Task.sleep(for: .milliseconds(100))
                }
                fail("Missing \(text) in terminal")
            }
            await expect("fn main()")
            guard let help = NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: .option, timestamp: 0,
                windowNumber: window.windowNumber, context: nil, characters: "˙",
                charactersIgnoringModifiers: "h", isARepeat: false, keyCode: 4)
            else { fail("Could not create Option+H key event") }
            terminal.keyDown(with: help)
            await expect("Topic lookup")
            terminal.send(txt: "a")
            await expect("A Rust IDE for the terminal")
            terminal.send(txt: "\r")
            terminal.send(txt: "\u{1b}[20~") // F9
            await expect("Success. Press any key.")
            terminal.send(txt: "\r// ")
            await expect("// fn main()")
            window.performClose(nil)
            await expect("Save all changes before exiting?")
            confirmed = true
            terminal.send(txt: "y")
            try? await Task.sleep(for: .seconds(10))
            fail("Editor did not quit")
        }
    }

    func complete(_ error: String?) -> Never {
        if let error { fail(error) }
        guard confirmed, (try? String(contentsOf: source, encoding: .utf8))?.hasPrefix("// fn main()") == true
        else { fail("Editor quit without saving") }
        try? FileManager.default.removeItem(at: directory)
        print("PASS: Turbo Rust window opened the project, built, edited, saved and quit")
        exit(EXIT_SUCCESS)
    }

    func fail(_ message: String) -> Never {
        try? FileManager.default.removeItem(at: directory)
        FileHandle.standardError.write(Data("Launch check failed: \(message)\n".utf8))
        exit(EXIT_FAILURE)
    }
}
