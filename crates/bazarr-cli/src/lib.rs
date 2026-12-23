#![doc = include_str!("../README.md")]

mod app;
mod catalogue;
mod cli;
mod commands;
mod ctx;
mod error;
mod handles;
mod log;
mod output;
#[cfg(test)]
mod test_support;
mod utils;
mod views;

pub use app::{run, run_with_client, run_with_env};
pub use cli::command;
pub use handles::{Input, Output, Stdio};
