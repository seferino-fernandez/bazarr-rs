//! Transport port and the authenticated reqwest adapter.

mod http;

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use http::http_error;
#[cfg(test)]
use http::parse_retry_after;
pub(crate) use http::{
    HttpSettings, HttpTransport, Incoming, Outgoing, RawBody, Target, Transport,
};
