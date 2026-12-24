use super::{BazarrClient, Expected};
use crate::Result;
use crate::call::Decode;
use crate::error::{Endpoint, Error};
use crate::transport::{Outgoing, RawBody, Target};
use reqwest::Method;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;

/// Builds one request to any Bazarr route, started by
/// [`BazarrClient::request`].
///
/// The request goes through the same transport as the typed endpoint
/// methods: it carries the API key, runs under the request timeout, and maps
/// statuses, masks the API key in errors and emits tracing events the same way.
/// [`send`](Self::send) decodes the whole JSON body as `T`, without unwrapping
/// Bazarr's `{"data": ...}` envelope; [`send_empty`](Self::send_empty)
/// ignores the body.
///
/// # Examples
///
/// ```no_run
/// use bazarr_core::{BazarrClient, Method, SecretString};
///
/// # async fn run() -> bazarr_core::Result<()> {
/// let client = BazarrClient::builder()
///     .api_key(SecretString::from("example-key"))
///     .build()?;
/// let status: serde_json::Value = client
///     .request(Method::GET, ["api", "system", "status"])
///     .send()
///     .await?;
/// client
///     .request(Method::POST, ["api", "system", "tasks"])
///     .query(&[("taskid", "update_series")])
///     .send_empty()
///     .await?;
/// # Ok(())
/// # }
/// ```
#[must_use = "a request sends nothing until `send` or `send_empty` is awaited"]
pub struct Request<'a> {
    client: &'a BazarrClient,
    method: Method,
    path: Vec<String>,
    query: Option<String>,
    body: RawBody,
    /// Holds the first argument that could not be encoded, reported when the
    /// request is sent.
    invalid: Option<Error>,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl BazarrClient {
    /// Starts a request to the route made of `segments`.
    ///
    /// Segments are appended under the base URL's path, such as
    /// `["api", "system", "status"]` for `/api/system/status`. Each segment is
    /// percent-encoded, so a `/` inside one stays part of that segment. A `.`
    /// or `..` segment, or one with a tab or line break, is rejected when the
    /// request is sent.
    pub fn request<'a>(
        &'a self,
        method: Method,
        segments: impl IntoIterator<Item = &'a str>,
    ) -> Request<'a> {
        Request {
            client: self,
            method,
            path: segments.into_iter().map(str::to_owned).collect(),
            query: None,
            body: RawBody::None,
            invalid: None,
        }
    }
}

impl Request<'_> {
    /// Appends `query`, encoded as `application/x-www-form-urlencoded`, to the
    /// query string.
    ///
    /// A sequence of pairs can repeat a key, such as
    /// `[("seriesid[]", 1), ("seriesid[]", 2)]`. A value that cannot be
    /// encoded is reported by the finishing call as [`Error::InvalidInput`],
    /// and no request is sent.
    pub fn query(mut self, query: &impl Serialize) -> Self {
        match serde_urlencoded::to_string(query) {
            Ok(encoded) if encoded.is_empty() => {}
            Ok(encoded) => {
                self.query = Some(match self.query.take() {
                    Some(existing) => format!("{existing}&{encoded}"),
                    None => encoded,
                });
            }
            Err(error) => self.reject("query", &error),
        }
        self
    }

    /// Sends `form` as an `application/x-www-form-urlencoded` body, replacing
    /// any earlier body.
    ///
    /// A value that cannot be encoded is reported by the finishing call as
    /// [`Error::InvalidInput`], and no request is sent.
    pub fn form(mut self, form: &impl Serialize) -> Self {
        match serde_urlencoded::to_string(form) {
            Ok(encoded) => self.body = RawBody::Form(encoded),
            Err(error) => self.reject("form", &error),
        }
        self
    }

    /// Sends `json` as an `application/json` body, replacing any earlier body.
    ///
    /// A value that cannot be serialized is reported by the finishing call as
    /// [`Error::InvalidInput`], and no request is sent.
    pub fn json(mut self, json: &impl Serialize) -> Self {
        match serde_json::to_vec(json) {
            Ok(encoded) => self.body = RawBody::Json(encoded),
            Err(error) => self.reject("json", &error),
        }
        self
    }

    /// Sends the request and decodes the whole JSON response body as `T`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when an argument could not be encoded
    /// or a segment is rejected, [`Error::Redirected`] for a 3xx response,
    /// the status errors of the typed methods ([`Error::Authentication`],
    /// [`Error::Forbidden`], [`Error::RateLimited`], [`Error::Api`]), the
    /// transport errors ([`Error::Http`], [`Error::Timeout`]), and
    /// [`Error::Deserialization`] when the body is not a `T`. For a mutating
    /// request, when [`Error::outcome_unknown`] is `true`, Bazarr may already
    /// have processed the request.
    ///
    /// # Cancel safety
    ///
    /// Dropping this future aborts the in-flight HTTP request. Read requests
    /// are cancel safe; mutating requests are **not** cancel safe because
    /// Bazarr may already have applied or queued the change.
    pub async fn send<T: DeserializeOwned>(self) -> Result<T> {
        self.finish(Decode::Bare(|body| serde_json::from_slice(body)))
            .await
    }

    /// Sends the request and ignores any success body.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`send`](Self::send), except
    /// [`Error::Deserialization`]. For a mutating request, when
    /// [`Error::outcome_unknown`] is `true`, Bazarr may already have
    /// processed the request.
    ///
    /// # Cancel safety
    ///
    /// Dropping this future aborts the in-flight HTTP request. Read requests
    /// are cancel safe; mutating requests are **not** cancel safe because
    /// Bazarr may already have applied or queued the change.
    pub async fn send_empty(self) -> Result<()> {
        self.finish(Decode::Empty(|_body| Ok(()))).await
    }

    async fn finish<T>(self, decode: Decode<T>) -> Result<T> {
        let Self {
            client,
            method,
            path,
            query,
            body,
            invalid,
        } = self;
        if let Some(error) = invalid {
            return Err(error);
        }
        let route_method = method.clone();
        let incoming = client
            .execute(Outgoing {
                method,
                target: Target::Raw { path, query, body },
            })
            .await?;
        client.respond(
            incoming,
            Expected {
                decode: &decode,
                decode_status: None,
                status_error: None,
            },
            Endpoint::raw(route_method),
        )
    }

    /// Records that the `field` argument could not be encoded, keeping the
    /// first such failure.
    fn reject(&mut self, field: &'static str, error: &impl fmt::Display) {
        if self.invalid.is_none() {
            self.invalid = Some(Error::invalid_input(field, error.to_string()));
        }
    }
}
