// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

import AppKit
import SwiftTerm

@MainActor
final class Launcher: NSObject, NSApplicationDelegate, NSWindowDelegate, LocalProcessTerminalViewDelegate {
    private let terminal = LocalProcessTerminalView(
        frame: NSRect(x: 0, y: 0, width: 960, height: 600),
        font: NSFont(name: "Menlo", size: 16), options: TerminalOptions())
    private var window: NSWindow?
    private var finished = false
    private let check = CommandLine.arguments.dropFirst().first == "--smoke-test" ? LaunchCheck() : nil

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.mainMenu = makeMenu()
        terminal.processDelegate = self
        terminal.optionAsMetaSide = .left
        terminal.nativeBackgroundColor = NSColor(srgbRed: 0, green: 0, blue: 2.0/3, alpha: 1)
        terminal.resize(cols: 96, rows: 30)
        let frame = terminal.getOptimalFrameSize()
        let window = NSWindow(contentRect: frame,
                              styleMask: [.titled, .closable, .miniaturizable, .resizable],
                              backing: .buffered, defer: false)
        self.window = window
        window.delegate = self
        window.isReleasedWhenClosed = false
        window.title = "Turbo Rust"
        window.contentView = terminal
        window.contentMinSize = NSSize(width: frame.width / 2, height: frame.height / 2)
        window.center()
        window.makeFirstResponder(terminal)
        if check == nil {
            NSApp.setActivationPolicy(.regular)
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
        }

        let home = FileManager.default.homeDirectoryForCurrentUser
        var env = ProcessInfo.processInfo.environment
        // Finder doesn't run a login shell. Include rustup and Homebrew without
        // sourcing shell startup files or interpreting any paths as commands.
        let cargo = env["CARGO_HOME"] ?? home.appendingPathComponent(".cargo").path
        env["PATH"] = [cargo + "/bin", "/opt/homebrew/bin", "/usr/local/bin",
                       env["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin"].joined(separator: ":")
        env["TERM"] = "xterm-256color"
        env["COLORTERM"] = "truecolor"
        env["LANG"] = env["LANG"] ?? "en_US.UTF-8"
        let directory = check?.directory ?? home
        env["PWD"] = directory.path
        if let check {
            do {
                try check.prepare()
            } catch {
                check.fail(error.localizedDescription)
            }
            env["XDG_STATE_HOME"] = directory.path
            check.run(terminal, window)
        }
        let cli = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/turbo-rust")
        terminal.startProcess(executable: cli.path, environment: env.map { "\($0.key)=\($0.value)" },
                              currentDirectory: directory.path)
    }

    // Let the IDE handle dirty buffers and running builds before closing its PTY.
    private func requestQuit() -> Bool {
        if finished { return true }
        // A running console program owns stdin while the IDE leaves its alternate screen.
        if terminal.terminalInputStateSnapshot()?.isAlternateBuffer == true {
            terminal.send([0x11]) // Ctrl+Q
        } else {
            NSSound.beep()
        }
        return false
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        requestQuit()
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        requestQuit() ? .terminateNow : .terminateCancel
    }

    func processFailedToStart(source: TerminalView, error: LocalProcessError) {
        finish(error: String(describing: error))
    }

    func processTerminated(source: TerminalView, exitCode: Int32?) {
        finish(error: exitCode == 0 ? nil : "The editor exited unexpectedly.")
    }

    private func finish(error: String?) {
        guard !finished else { return }
        finished = true
        if let check { check.complete(error) }
        if let error {
            let alert = NSAlert()
            alert.messageText = "Turbo Rust could not run"
            alert.informativeText = error
            alert.runModal()
        }
        NSApp.terminate(nil)
    }

    func sizeChanged(source: LocalProcessTerminalView, newCols: Int, newRows: Int) {}
    func setTerminalTitle(source: LocalProcessTerminalView, title: String) {}
    func hostCurrentDirectoryUpdate(source: TerminalView, directory: String?) {}

    private func makeMenu() -> NSMenu {
        let bar = NSMenu()
        func submenu(_ title: String) -> NSMenu {
            let menu = NSMenu(title: title)
            bar.addItem(withTitle: title, action: nil, keyEquivalent: "").submenu = menu
            return menu
        }
        let app = submenu("Turbo Rust")
        app.addItem(withTitle: "Quit Turbo Rust", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let edit = submenu("Edit")
        edit.addItem(withTitle: "Copy", action: #selector(TerminalView.copy(_:)), keyEquivalent: "c")
        edit.addItem(withTitle: "Paste", action: #selector(TerminalView.paste(_:)), keyEquivalent: "v")
        let windows = submenu("Window")
        windows.addItem(withTitle: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        windows.addItem(withTitle: "Minimize", action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m")
        windows.addItem(withTitle: "Enter Full Screen", action: #selector(NSWindow.toggleFullScreen(_:)),
                        keyEquivalent: "f").keyEquivalentModifierMask = [.command, .control]
        return bar
    }
}

let app = NSApplication.shared
let launcher = Launcher()
app.delegate = launcher
app.run()
