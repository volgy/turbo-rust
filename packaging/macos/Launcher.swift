// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

import Foundation

// Terminal launches the same CLI that is available to shell users. Pass paths
// as arguments so spaces and shell metacharacters need no quoting.
let cli = Bundle.main.bundleURL.appendingPathComponent("Contents/MacOS/turbo-rust")
let open = Process()
open.executableURL = URL(fileURLWithPath: "/usr/bin/open")
open.arguments = ["-a", "Terminal", cli.path]
try open.run()
open.waitUntilExit()
exit(open.terminationStatus)
