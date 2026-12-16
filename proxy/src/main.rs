//! wire-xray: sits between an MCP host and a stdio MCP server and prints
//! every JSON-RPC message that crosses the wire, classified as request,
//! response or notification. The host and the server never notice it.
//!
//! Usage: wire-xray [--log FILE] -- <server command> [args...]

use serde_json::Value;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

type Sink = Arc<Mutex<Box<dyn Write + Send>>>;
type Pending = Arc<Mutex<HashMap<String, (String, Instant)>>>;

#[derive(Clone, Copy)]
enum Dir {
    HostToServer,
    ServerToHost,
}

impl Dir {
    /// Each side numbers its own requests: host id 1 and server id 1 are different.
    fn key(self, id: &str) -> String {
        match self {
            Dir::HostToServer => format!("h:{id}"),
            Dir::ServerToHost => format!("s:{id}"),
        }
    }
    fn other(self) -> Dir {
        match self {
            Dir::HostToServer => Dir::ServerToHost,
            Dir::ServerToHost => Dir::HostToServer,
        }
    }
    fn arrow(self) -> &'static str {
        match self {
            Dir::HostToServer => "host ──▶ server",
            Dir::ServerToHost => "host ◀── server",
        }
    }
}

fn describe(dir: Dir, line: &str, pending: &Pending) -> String {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return format!(
                "{}  ⚠ NOT JSON-RPC — something wrote plain text to stdout:\n    {}\n    (on stdio, stdout belongs to the protocol; log to stderr instead)",
                dir.arrow(),
                line
            )
        }
    };

    // Batches are arrays of messages.
    if let Value::Array(items) = &msg {
        let parts: Vec<String> = items
            .iter()
            .map(|m| describe(dir, &m.to_string(), pending))
            .collect();
        return format!("{}  BATCH of {}\n{}", dir.arrow(), items.len(), parts.join("\n"));
    }

    let id = msg.get("id").map(|v| v.to_string());
    let method = msg.get("method").and_then(Value::as_str);
    let pretty = serde_json::to_string_pretty(&msg).unwrap_or_else(|_| line.to_string());

    let header = match (method, &id) {
        (Some(m), Some(id)) => {
            pending
                .lock()
                .unwrap()
                .insert(dir.key(id), (m.to_string(), Instant::now()));
            format!("REQUEST  {m}  (id {id}: an answer is expected)")
        }
        (Some(m), None) => format!("NOTIFICATION  {m}  (no id: nobody will answer)"),
        (None, Some(id)) => {
            let kind = if msg.get("error").is_some() { "ERROR RESPONSE" } else { "RESPONSE" };
            // A response travels the opposite way of its request.
            match pending.lock().unwrap().remove(&dir.other().key(id)) {
                Some((m, t)) => format!(
                    "{kind}  to {m}  (id {id}, {} ms)",
                    t.elapsed().as_millis()
                ),
                None => format!("{kind}  (id {id}, no matching request seen)"),
            }
        }
        (None, None) => "UNKNOWN shape (no method, no id)".to_string(),
    };

    let body: String = pretty.lines().map(|l| format!("    {l}\n")).collect();
    format!("{}  {}\n{}", dir.arrow(), header, body.trim_end())
}

fn log(sink: &Sink, text: &str) {
    let mut s = sink.lock().unwrap();
    let _ = writeln!(s, "{text}\n");
    let _ = s.flush();
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut log_path: Option<String> = None;
    if args.first().map(String::as_str) == Some("--log") && args.len() > 1 {
        log_path = Some(args[1].clone());
        args.drain(0..2);
    }
    if args.first().map(String::as_str) == Some("--") {
        args.remove(0);
    }
    if args.is_empty() {
        eprintln!("usage: wire-xray [--log FILE] -- <server command> [args...]");
        std::process::exit(2);
    }

    // Logs never go to stdout: stdout is the protocol channel to the host.
    let sink: Sink = Arc::new(Mutex::new(match &log_path {
        Some(p) => Box::new(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(p)
                .expect("cannot open log file"),
        ),
        None => Box::new(io::stderr()),
    }));
    let pending: Pending = Arc::new(Mutex::new(HashMap::new()));

    let mut child = Command::new(&args[0])
        .args(&args[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| {
            eprintln!("wire-xray: cannot start {}: {e}", args[0]);
            std::process::exit(1);
        });

    let mut child_in = child.stdin.take().unwrap();
    let child_out = child.stdout.take().unwrap();
    let child_err = child.stderr.take().unwrap();

    // host -> server
    {
        let (sink, pending) = (sink.clone(), pending.clone());
        thread::spawn(move || {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                log(&sink, &describe(Dir::HostToServer, &line, &pending));
                if writeln!(child_in, "{line}").and_then(|_| child_in.flush()).is_err() {
                    break;
                }
            }
            // Closing the server's stdin is how a stdio host says goodbye.
        });
    }

    // server stderr: the legitimate place for logs
    {
        let sink = sink.clone();
        thread::spawn(move || {
            for line in BufReader::new(child_err).lines().map_while(Result::ok) {
                log(&sink, &format!("server stderr  {line}"));
            }
        });
    }

    // server -> host (main thread)
    let mut out = io::stdout().lock();
    for line in BufReader::new(child_out).lines().map_while(Result::ok) {
        log(&sink, &describe(Dir::ServerToHost, &line, &pending));
        if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
            break;
        }
    }

    let status = child.wait().map(|s| s.code().unwrap_or(1)).unwrap_or(1);
    log(&sink, &format!("server exited with code {status}"));
    std::process::exit(status);
}
