// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

use crate::stdio::Transport;
use serde_json::{Value, json};
use std::{env, io, path::Path, process::Command};

fn adapter() -> Command {
    if let Some(path) = env::var_os("TURBO_RUST_LLDB_DAP") {
        return Command::new(path);
    }
    #[cfg(target_os = "macos")]
    if let Ok(found) = Command::new("xcrun").args(["--find", "lldb-dap"]).output()
        && found.status.success()
    {
        return Command::new(String::from_utf8_lossy(&found.stdout).trim());
    }
    Command::new("lldb-dap")
}

pub struct Client {
    transport: Transport,
    seq: u64,
}

impl Client {
    pub fn start(root: &Path) -> io::Result<Self> {
        let transport = Transport::start(adapter().current_dir(root)).map_err(|e| {
            io::Error::other(format!(
                "Cannot start lldb-dap: {e}. Set TURBO_RUST_LLDB_DAP to its full path."
            ))
        })?;
        let mut client = Client { transport, seq: 0 };
        client.request(
            "initialize",
            json!({
                "clientID": "turbo-rust", "adapterID": "lldb",
                "pathFormat":"path", "linesStartAt1": true, "columnsStartAt1": true
            }),
        )?;
        Ok(client)
    }

    pub fn request(&mut self, command: &str, arguments: Value) -> io::Result<u64> {
        self.seq += 1;
        self.transport.send(json!({
            "seq":self.seq, "type":"request", "command":command, "arguments":arguments
        }))?;
        Ok(self.seq)
    }

    pub fn next(&self) -> io::Result<Option<Value>> {
        self.transport.next()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Give LLDB a chance to terminate its own debuggee, including on IDE exit.
        let _ = self.request("disconnect", json!({"terminateDebuggee":true}));
    }
}
