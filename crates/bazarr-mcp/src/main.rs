#![doc = include_str!("../README.md")]

mod app;
mod commands;
mod config;
mod log;
mod shared;
mod stdio;
#[cfg(test)]
mod test_support;
mod tools;

use std::process::ExitCode;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    app::run().await
}
