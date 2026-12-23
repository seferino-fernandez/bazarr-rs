//! Resolves [`Config`](super::Config) from overrides, the environment and `config.toml`.
//!
//! Only the winning API-key source is read, so a lower layer's key file is
//! never opened. Surrounding whitespace is removed from file-based secrets,
//! and a blank winning key is an error rather than a fall-through.

mod resolve;

#[cfg(test)]
mod tests;

pub use resolve::{ConfigOverrides, default_config_path};
