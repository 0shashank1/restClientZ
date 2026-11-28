#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

//! The real server binary writes logs to stderr and only LSP frames to stdout.

use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};

use serde_json::{json, Value};

fn frame(message: &Value) -> Vec<u8> {
    let body = serde_json::to_string(message).expect("serializable test message");
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

fn read_frame<R: Read>(reader: &mut R) -> Value {
    let mut headers = Vec::new();
    let mut byte = [0_u8; 1];
    loop {
        reader
            .read_exact(&mut byte)
            .expect("server sends a framed LSP message");
        headers.push(byte[0]);
        if headers.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let headers = String::from_utf8(headers).expect("LSP headers are ASCII");
    let length = headers
        .lines()
        .find_map(|line| line.strip_prefix("Content-Length: "))
        .expect("Content-Length header")
        .trim()
        .parse::<usize>()
        .expect("numeric Content-Length");
    let mut body = vec![0_u8; length];
    reader.read_exact(&mut body).expect("read LSP body");
    serde_json::from_slice(&body).expect("server body is JSON")
}

#[test]
fn binary_logs_to_stderr_and_reserves_stdout_for_protocol() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_restclient-lsp"))
        .env("RESTCLIENT_LOG", "info")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn restclient-lsp binary");
    let mut stdin = child.stdin.take().expect("child stdin");
    let mut stdout = child.stdout.take().expect("child stdout");
    let mut stderr = child.stderr.take().expect("child stderr");

    let initialize = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"processId": null, "rootUri": null, "capabilities": {}}
    });
    stdin
        .write_all(&frame(&initialize))
        .expect("send initialize");
    stdin.flush().expect("flush initialize");
    let response = read_frame(&mut stdout);
    assert_eq!(response["id"], 1);
    assert_eq!(response["result"]["serverInfo"]["name"], "restclient-lsp");

    let shutdown = json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown", "params": null});
    stdin.write_all(&frame(&shutdown)).expect("send shutdown");
    stdin.flush().expect("flush shutdown");
    let response = read_frame(&mut stdout);
    assert_eq!(response["id"], 2);

    let exit = json!({"jsonrpc": "2.0", "method": "exit", "params": {}});
    stdin.write_all(&frame(&exit)).expect("send exit");
    stdin.flush().expect("flush exit");
    drop(stdin);

    let status = child.wait().expect("wait for server");
    assert!(status.success());

    let mut trailing_stdout = Vec::new();
    stdout
        .read_to_end(&mut trailing_stdout)
        .expect("read remaining stdout");
    assert!(
        trailing_stdout.is_empty(),
        "stdout contained bytes outside LSP frames: {:?}",
        String::from_utf8_lossy(&trailing_stdout)
    );

    let mut log_output = String::new();
    stderr
        .read_to_string(&mut log_output)
        .expect("read server logs");
    assert!(log_output.contains("initializing restclient-lsp"));
    assert!(log_output.contains("shutting down restclient-lsp"));
}
