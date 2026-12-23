#![doc = include_str!("../README.md")]

#[cfg(feature = "cli")]
pub mod cli;
mod macros;
#[cfg(feature = "mcp")]
pub mod mcp;
mod operation;
pub mod ops;
mod output;
mod receipt;
mod run;
mod spec;
mod visit;

#[cfg(feature = "mcp")]
pub use mcp::McpOperation;
pub use operation::{Operation, Visitor};
pub use output::SubtitleCuesPage;
pub use receipt::{Receipt, ReceiptIds};
pub use run::{Failure, NoArgs, Result, Run};
#[cfg(feature = "mcp")]
pub use spec::McpFace;
#[cfg(feature = "cli")]
pub use spec::{CliFace, Shortcut};
pub use spec::{Policy, Spec};
pub use visit::visit;
