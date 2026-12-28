// swift-tools-version: 6.0
// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

import PackageDescription

let package = Package(
    name: "TurboRust",
    platforms: [.macOS(.v13)],
    dependencies: [
        .package(url: "https://github.com/migueldeicaza/SwiftTerm.git", exact: "1.99.6")
    ],
    targets: [
        .executableTarget(name: "Launcher", dependencies: ["SwiftTerm"], path: "Sources")
    ]
)
