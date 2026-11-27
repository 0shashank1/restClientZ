//! REST Client CLI binary.
//!
//! Commands (`send`, `curl`, `check`, `envs`) reuse the syntax, core and HTTP
//! crates. This module only parses argv, dispatches and maps results to the
//! documented exit codes; all behaviour lives in sibling modules.

mod cli;
mod commands;
mod runtime;
mod settings;

use cli::{parse_args, Command, ExitCode};

#[tokio::main]
async fn main() {
    let cli = match parse_args(std::env::args_os().skip(1)) {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            std::process::exit(ExitCode::Usage.code());
        }
    };

    let result = match cli.command {
        Command::Send(args) => commands::run_send(&args).await,
        Command::Curl(args) => commands::run_curl(&args),
        Command::Check(args) => commands::run_check(&args),
        Command::Envs(args) => commands::run_envs(&args),
    };

    match result {
        Ok(code) => {
            if code != ExitCode::Ok {
                std::process::exit(code.code());
            }
        }
        Err(error) => {
            eprintln!("error: {error}");
            std::process::exit(ExitCode::Error.code());
        }
    }
}
