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

fn main() -> ExitCode {
    app::run()
}
