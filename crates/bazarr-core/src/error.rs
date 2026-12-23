//! Errors produced by configuration, input types and Bazarr API operations.
//!
//! Every fallible function in this crate returns [`enum@Error`] through the
//! crate-level [`Result`] alias, including the constructors of
//! input types, which report [`Error::InvalidInput`] before any request exists.

mod api;
mod config;
mod decode;
mod http;
mod variants;

#[cfg(test)]
mod tests;

pub use api::ApiError;
pub(crate) use api::MAX_ERROR_BODY_BYTES;
pub use config::ConfigError;
pub use decode::{DeserializationError, Endpoint};
pub(crate) use http::HttpCause;
pub use http::{HttpError, TimeoutKind};
pub use variants::{Error, Result};
