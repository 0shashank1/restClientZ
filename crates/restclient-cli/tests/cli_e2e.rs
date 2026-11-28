//! End-to-end CLI tests against a local wiremock server.
//!
//! These run the built `restclient` binary with the same argv Zed tasks use,
//! so argument handling, environment loading, output files and exit codes are
//! exercised together rather than only through library calls.

#![allow(clippy::expect_used)] // test fixtures must fail loudly

use std::{
    ffi::OsString,
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::Value;
use wiremock::{
    matchers::{header, method, path},
    Mock, MockServer, ResponseTemplate,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    server: MockServer,
}

impl Fixture {
    async fn new() -> Self {
        let server = MockServer::start().await;
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "restclient-cli-e2e-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(root.join(".zed")).expect("create workspace");
        Self { root, server }
    }

    fn settings(&self, active: &str, environments: &str) -> PathBuf {
        let path = self.root.join(".zed/settings.json");
        let text =
            format!("{{\"activeEnvironment\":\"{active}\",\"environments\":{environments}}}");
        fs::write(&path, text).expect("write settings");
        path
    }

    fn request_file(&self, name: &str, source: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, source).expect("write request file");
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_restclient"))
}

async fn run(args: impl IntoIterator<Item = OsString>) -> Output {
    let args: Vec<OsString> = args.into_iter().collect();
    tokio::task::spawn_blocking(move || binary().args(args).output().expect("spawn CLI"))
        .await
        .expect("join CLI task")
}

async fn run_with_stdin(args: impl IntoIterator<Item = OsString>, stdin: &str) -> Output {
    let args: Vec<OsString> = args.into_iter().collect();
    let input = stdin.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut child = binary()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn CLI");
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(input.as_bytes())
                .expect("write prompt stdin");
        }
        child.wait_with_output().expect("wait for CLI")
    })
    .await
    .expect("join CLI task")
}

fn strings(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}

fn text(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("UTF-8 stdout")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("UTF-8 stderr")
}

const REQUESTS: &str = "### first\nGET {{host}}/hello\n\n### second\n# @name login\nPOST {{host}}/echo\nContent-Type: application/json\nAuthorization: Bearer super-secret\n\n{\"token\":\"secret-value\"}\n";

#[tokio::test]
async fn send_line_name_all_format_env_and_output() {
    let fixture = Fixture::new().await;
    let host = fixture.server.uri();
    let environments = format!("{{\"dev\":{{\"host\":\"{host}\"}}}}");
    let settings = fixture.settings("dev", &environments);
    let file = fixture.request_file("demo.http", REQUESTS);
    let file_text = file.to_string_lossy().into_owned();
    let settings_text = settings.to_string_lossy().into_owned();

    Mock::given(method("GET"))
        .and(path("/hello"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "application/json")
                .insert_header("set-cookie", "session=super-secret")
                .set_body_bytes(r#"{"message":"hi"}"#.as_bytes().to_vec()),
        )
        .expect(2)
        .mount(&fixture.server)
        .await;
    Mock::given(method("POST"))
        .and(path("/echo"))
        .and(header("authorization", "Bearer super-secret"))
        .respond_with(
            ResponseTemplate::new(201)
                .insert_header("content-type", "text/plain")
                .set_body_string("created"),
        )
        .expect(2)
        .mount(&fixture.server)
        .await;

    let output = run(strings(&[
        "send",
        &file_text,
        "--line",
        "2",
        "--env",
        "dev",
        "--format",
        "json",
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    let value: Value = serde_json::from_str(&text(&output)).expect("JSON output");
    assert_eq!(value["status"], 200);
    assert_eq!(value["body"]["message"], "hi", "full output: {value}");
    assert!(!text(&output).contains("super-secret"));

    let output_path = fixture.root.join("single.httpresp");
    let output_text = output_path.to_string_lossy().into_owned();
    let output = run(strings(&[
        "send",
        &file_text,
        "--name",
        "login",
        "--format",
        "raw",
        "--output",
        &output_text,
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        fs::read_to_string(&output_path).expect("response file"),
        "created"
    );

    let directory = fixture.root.join("responses");
    let directory_text = directory.to_string_lossy().into_owned();
    let output = run(strings(&[
        "send",
        &file_text,
        "--all",
        "--format",
        "pretty",
        "--output",
        &directory_text,
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(directory.join("01-request.httpresp").is_file());
    let second = fs::read_to_string(directory.join("02-login.httpresp")).expect("second file");
    assert!(second.starts_with("HTTP/1.1 201"));
    assert!(!second.contains("super-secret"));
    fixture.server.verify().await;
}

#[tokio::test]
async fn tasks_json_style_invocation_uses_absolute_file_and_row() {
    let fixture = Fixture::new().await;
    let host = fixture.server.uri();
    let environments = format!("{{\"dev\":{{\"host\":\"{host}\"}}}}");
    let settings = fixture.settings("dev", &environments);
    let file = fixture.request_file("task.http", REQUESTS);
    let file_text = file.to_string_lossy().into_owned();
    let settings_text = settings.to_string_lossy().into_owned();

    Mock::given(method("POST"))
        .and(path("/echo"))
        .respond_with(ResponseTemplate::new(200).set_body_string("from task"))
        .expect(1)
        .mount(&fixture.server)
        .await;

    // Exactly the argv shape from prompt.md §5.5 / .zed/tasks.json.
    let output = run(strings(&[
        "send",
        &file_text,
        "--line",
        "6",
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(text(&output).contains("from task"));
    fixture.server.verify().await;
}

#[tokio::test]
async fn check_exits_nonzero_on_diagnostics() {
    let fixture = Fixture::new().await;
    let file = fixture.request_file("bad.http", "### bad\nGET {{unclosed\n");
    let file_text = file.to_string_lossy().into_owned();

    let output = run(strings(&["check", &file_text])).await;
    assert_eq!(output.status.code(), Some(3));
    assert!(stderr(&output).contains("UnclosedVariable"));

    let clean = fixture.request_file("clean.http", "### ok\nGET https://example.com/\n");
    let clean_text = clean.to_string_lossy().into_owned();
    let output = run(strings(&["check", &clean_text])).await;
    assert!(output.status.success(), "{}", stderr(&output));
}

#[tokio::test]
async fn fail_on_http_error_uses_dedicated_exit_code() {
    let fixture = Fixture::new().await;
    let host = fixture.server.uri();
    let environments = format!("{{\"dev\":{{\"host\":\"{host}\"}}}}");
    let settings = fixture.settings("dev", &environments);
    let file = fixture.request_file("error.http", "### fail\nGET {{host}}/boom\n");
    let file_text = file.to_string_lossy().into_owned();
    let settings_text = settings.to_string_lossy().into_owned();

    Mock::given(method("GET"))
        .and(path("/boom"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&fixture.server)
        .await;

    let output = run(strings(&[
        "send",
        &file_text,
        "--line",
        "2",
        "--fail-on-http-error",
        "--settings",
        &settings_text,
    ]))
    .await;
    assert_eq!(output.status.code(), Some(4));

    let output = run(strings(&[
        "send",
        &file_text,
        "--line",
        "2",
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
}

#[tokio::test]
async fn prompt_values_come_from_flags_or_stdin() {
    let fixture = Fixture::new().await;
    let host = fixture.server.uri();
    let environments = format!("{{\"dev\":{{\"host\":\"{host}\"}}}}");
    let settings = fixture.settings("dev", &environments);
    let file = fixture.request_file(
        "prompt.http",
        "### prompt\n# @prompt token\nPOST {{host}}/echo\nAuthorization: Bearer {{token}}\n\n{\"id\":1}\n",
    );
    let file_text = file.to_string_lossy().into_owned();
    let settings_text = settings.to_string_lossy().into_owned();

    for secret in ["flag-secret", "stdin-secret"] {
        Mock::given(method("POST"))
            .and(path("/echo"))
            .and(header("authorization", format!("Bearer {secret}")))
            .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
            .expect(1)
            .mount(&fixture.server)
            .await;
    }

    let output = run(strings(&[
        "send",
        &file_text,
        "--line",
        "2",
        "--env",
        "dev",
        "--prompt",
        "token=flag-secret",
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!text(&output).contains("flag-secret"));
    assert!(!stderr(&output).contains("flag-secret"));

    let output = run_with_stdin(
        strings(&[
            "send",
            &file_text,
            "--line",
            "2",
            "--env",
            "dev",
            "--settings",
            &settings_text,
        ]),
        "token=stdin-secret\n",
    )
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!text(&output).contains("stdin-secret"));
    assert!(!stderr(&output).contains("stdin-secret"));

    let output = run(strings(&[
        "send",
        &file_text,
        "--line",
        "2",
        "--env",
        "dev",
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unresolved variable 'token'"));
}

#[tokio::test]
async fn curl_prints_redacted_command() {
    let fixture = Fixture::new().await;
    let file = fixture.request_file(
        "curl.http",
        "### curl\nGET https://user:password@example.com/api?token=abc123\nAuthorization: Bearer secret-token\n",
    );
    let file_text = file.to_string_lossy().into_owned();

    let output = run(strings(&["curl", &file_text, "--line", "2"])).await;
    assert!(output.status.success(), "{}", stderr(&output));
    let command = text(&output);
    assert!(command.starts_with("curl -X GET"));
    assert!(command.contains("***"));
    assert!(!command.contains("password"));
    assert!(!command.contains("abc123"));
    assert!(!command.contains("secret-token"));
}

#[tokio::test]
async fn envs_lists_named_environments_and_active_marker() {
    let fixture = Fixture::new().await;
    let settings = fixture.settings("dev", r#"{"dev":{"host":"one"},"prod":{"host":"two"}}"#);
    let settings_text = settings.to_string_lossy().into_owned();
    let workspace_text = fixture.root.to_string_lossy().into_owned();

    let output = run(strings(&[
        "envs",
        "--workspace",
        &workspace_text,
        "--settings",
        &settings_text,
    ]))
    .await;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(text(&output), "dev (active)\nprod\n");
}
