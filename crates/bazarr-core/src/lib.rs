#![doc = include_str!("../README.md")]

mod as_sent;
mod base_url;
mod blacklist;
mod call;
pub mod client;
pub mod config;
#[cfg(feature = "config")]
pub mod env;
pub mod error;
mod history;
mod id;
mod library;
pub mod models;
mod pagination;
pub mod prelude;
mod providers;
mod shared;
mod subtitles;
mod system;
#[cfg(feature = "test-util")]
pub mod testing;
mod transport;
mod window;
mod wire;
mod wire_enum;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use base_url::BaseUrl;
pub use client::{BazarrClient, BazarrClientBuilder, Request};
#[cfg(feature = "config")]
pub use config::{Config, ConfigOverrides};
pub use error::{ApiError, Error, Result};
pub use reqwest::Method;
pub use secrecy::{ExposeSecret, SecretString};
