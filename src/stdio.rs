// Copyright (C) 2026 Peter Volgyesi and contributors
// SPDX-License-Identifier: GPL-3.0-only

//! Byte-counted JSON framing shared by LLDB (DAP) and rust-analyzer (LSP).
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Write},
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
            return Err(io::Error::other("server disconnected"));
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
        .ok_or_else(|| io::Error::other("Invalid server response size"))?;
    let mut data = vec![0; n];
    reader.read_exact(&mut data)?;
    serde_json::from_slice(&data).map_err(io::Error::other)
}

pub struct Transport {
    child: Child,
    input: ChildStdin,
    messages: Receiver<io::Result<Value>>,
}

impl Transport {
    pub fn start(command: &mut Command) -> io::Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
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
        Ok(Self {
            child,
            input,
            messages,
        })
    }

    pub fn send(&mut self, message: Value) -> io::Result<()> {
        let bytes = serde_json::to_vec(&message)?;
        write!(self.input, "Content-Length: {}\r\n\r\n", bytes.len())?;
        self.input.write_all(&bytes)
    }

    pub fn next(&self) -> io::Result<Option<Value>> {
        match self.messages.try_recv() {
            Ok(result) => result.map(Some),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(io::Error::other("server stopped unexpectedly")),
        }
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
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
