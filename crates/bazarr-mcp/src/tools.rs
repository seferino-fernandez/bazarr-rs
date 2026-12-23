//! MCP tool implementations for the Bazarr API.

#[cfg(test)]
mod body_tests;
mod catalogue;
mod confirm;
mod error;
mod finalize;
mod handler;
mod pipeline;
#[cfg(test)]
mod pipeline_tests;
mod schema;
mod server;
#[cfg(test)]
mod snapshot_tests;

pub(crate) use handler::{AppTools, Settings};
