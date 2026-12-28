// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! LLDB's stdio Debug Adapter Protocol transport. Only the reader thread
//! blocks on responses, so that a running program never owns the editor.
use serde_json::{Value, json};
use std::{
    env,
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

fn read_message(reader: &mut impl BufRead) -> io::Result<Value> {
    let mut length = None;
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header)? == 0 {
            return Err(io::Error::other("LLDB disconnected"));
        }
        if header.trim().is_empty() {
            break;
        }
        if let Some(value) = header.strip_prefix("Content-Length:") {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let n = length
        .filter(|n| *n <= 16 * 1024 * 1024)
        .ok_or_else(|| io::Error::other("Invalid LLDB response size"))?;
    let mut data = vec![0; n];
    reader.read_exact(&mut data)?;
    serde_json::from_slice(&data).map_err(io::Error::other)
}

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
    child: Child,
    input: ChildStdin,
    messages: Receiver<io::Result<Value>>,
    seq: u64,
}

impl Client {
    pub fn start(root: &Path) -> io::Result<Self> {
        let mut child = adapter()
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                io::Error::other(format!(
                    "Cannot start lldb-dap: {e}. Set TURBO_RUST_LLDB_DAP to its full path."
                ))
            })?;
        let input = child.stdin.take().unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let (tx, messages) = mpsc::sync_channel(256);
        thread::spawn(move || {
            loop {
                let packet = read_message(&mut reader);
                let failed = packet.is_err();
                if tx.send(packet).is_err() || failed {
                    break;
                }
            }
        });
        let mut client = Client {
            child,
            input,
            messages,
            seq: 0,
        };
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
        let bytes = serde_json::to_vec(&json!({
            "seq": self.seq, "type":"request", "command":command, "arguments":arguments
        }))?;
        write!(self.input, "Content-Length: {}\r\n\r\n", bytes.len())?;
        self.input.write_all(&bytes)?;
        Ok(self.seq)
    }

    pub fn next(&self) -> io::Result<Option<Value>> {
        match self.messages.try_recv() {
            Ok(result) => result.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(io::Error::other("LLDB stopped unexpectedly")),
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Give LLDB a chance to terminate its own debuggee, including on IDE exit.
        let _ = self.request("disconnect", json!({"terminateDebuggee":true}));
        for _ in 0..50 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_are_byte_counted_and_can_arrive_back_to_back() {
        let data = r#"{"output":"π"}"#;
        let packet = format!("Content-Length: {}\r\n\r\n{data}", data.len());
        let mut stream = io::Cursor::new(packet.repeat(2));
        for _ in 0..2 {
            assert_eq!(read_message(&mut stream).unwrap()["output"], "π");
        }
        assert!(read_message(&mut stream).is_err());
        assert!(read_message(&mut &b"Content-Length: 999999999\r\n\r\n"[..]).is_err());
    }
}
