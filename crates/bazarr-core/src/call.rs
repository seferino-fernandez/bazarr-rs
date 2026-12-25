//! Plain descriptions of Bazarr API calls.
//!
//! Each endpoint method builds a [`Call`] and hands it to the client's one
//! private `send`, which owns the transport: authentication, user agent, status
//! handling, rate-limit mapping, and decoding. A [`Call`] holds no I/O, so
//! the exact wire shape of every endpoint can be checked without a server.

use crate::error::{ApiError, Error};
use crate::models::{JobId, SubtitleUpload};
use crate::pagination::{Page, Paging};
use crate::shared::Envelope;
use crate::window;
use crate::wire::{Pairs, Query};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use std::fmt;

/// Names an endpoint path as its segments, such as `["api", "series"]` for
/// `/api/series`.
pub(crate) type Segments = &'static [&'static str];

/// Decodes a response body into an endpoint's output.
pub(crate) type Decoder<T> = fn(&[u8]) -> serde_json::Result<T>;

/// Decodes a response body into an endpoint's output with values the decoder
/// captured from the endpoint's arguments.
pub(crate) type BoxedDecoder<T> = Box<dyn Fn(&[u8]) -> serde_json::Result<T> + Send>;

/// Names how a success body becomes the endpoint's output, and carries the
/// decoder that does it, so a mode and its decoder travel as one value.
pub(crate) enum Decode<T> {
    /// Unwraps the `{"data": ...}` envelope.
    Envelope(Decoder<T>),
    /// Decodes the body as the output type itself.
    Bare(Decoder<T>),
    /// Decodes a `{"data": [...], "total": n}` [`Page`].
    Page(Decoder<T>),
    /// Accepts any success status and ignores the body.
    Empty(Decoder<T>),
    /// Unwraps the `{"data": [...]}` envelope and keeps one window of its
    /// array, with a decoder that captures the window's bounds.
    Window(BoxedDecoder<T>),
}

/// Names a [`Decode`] mode without its decoder, so requests compare equal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DecodeKind {
    /// Names [`Decode::Envelope`].
    Envelope,
    /// Names [`Decode::Bare`].
    Bare,
    /// Names [`Decode::Page`].
    Page,
    /// Names [`Decode::Empty`].
    Empty,
    /// Names [`Decode::Window`].
    Window,
}

impl<T> Decode<T> {
    /// Returns the mode this decode names.
    pub(crate) fn kind(&self) -> DecodeKind {
        match self {
            Self::Envelope(_) => DecodeKind::Envelope,
            Self::Bare(_) => DecodeKind::Bare,
            Self::Page(_) => DecodeKind::Page,
            Self::Empty(_) => DecodeKind::Empty,
            Self::Window(_) => DecodeKind::Window,
        }
    }

    /// Decodes a response body into the output.
    pub(crate) fn apply(&self, body: &[u8]) -> serde_json::Result<T> {
        match self {
            Self::Envelope(decoder)
            | Self::Bare(decoder)
            | Self::Page(decoder)
            | Self::Empty(decoder) => decoder(body),
            Self::Window(decoder) => decoder(body),
        }
    }
}

impl<T: DeserializeOwned + 'static> Decode<Page<T>> {
    /// Cuts the page that `paging` asks for from a `{"data": [...]}` reply
    /// holding every row, whose count is the page's total.
    pub(crate) fn cut_page(paging: Paging) -> Self {
        let (start, length) = paging.bounds();
        Self::Window(Box::new(move |body| {
            window::decode(body, start, length).map(|(data, total)| Page {
                data,
                total: total as u64,
            })
        }))
    }
}

impl<T> fmt::Debug for Decode<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind().fmt(f)
    }
}

/// Names the error a mapped non-success status becomes in place of
/// [`Error::Api`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StatusError {
    /// Becomes [`Error::BackupNotDeleted`].
    BackupNotDeleted {
        /// Names the backup file the request addressed.
        filename: String,
    },
    /// Becomes [`Error::JobNotPending`].
    JobNotPending {
        /// Identifies the job the request addressed.
        id: JobId,
    },
}

impl StatusError {
    /// Builds the error for the `response` that had the mapped status.
    pub(crate) fn into_error(self, response: ApiError) -> Error {
        match self {
            Self::BackupNotDeleted { filename } => Error::BackupNotDeleted { filename, response },
            Self::JobNotPending { id } => Error::JobNotPending { id, response },
        }
    }
}

/// Describes the request body.
#[derive(Debug)]
pub(crate) enum Body {
    /// Sends no body.
    None,
    /// Sends one `multipart/form-data` file part, streamed from the open file.
    Multipart {
        /// Names the form field.
        field: &'static str,
        /// Holds the file to upload and its filename.
        upload: SubtitleUpload,
    },
}

/// Describes one Bazarr API call and how to decode its response into `T`.
#[derive(Debug)]
pub(crate) struct Call<T> {
    /// Contains the HTTP method.
    pub(crate) method: Method,
    /// Contains the endpoint path as its segments, such as `["api", "series"]`.
    pub(crate) path: Segments,
    /// Contains the query-string pairs in wire order.
    pub(crate) query: Pairs,
    /// Contains the request body.
    pub(crate) body: Body,
    /// Names how a success body is decoded and carries its decoder.
    pub(crate) decode: Decode<T>,
    /// Names a non-success status whose body is decoded like a success when
    /// it can be, and reported as [`Error::Api`] otherwise.
    pub(crate) decode_status: Option<StatusCode>,
    /// Names a non-success status that becomes a specific error instead of
    /// [`Error::Api`], when it is not decoded as a success.
    pub(crate) status_error: Option<(StatusCode, StatusError)>,
}

impl<T: DeserializeOwned> Call<T> {
    /// Describes a call whose response wraps `T` in a `data` envelope.
    pub(crate) fn envelope(method: Method, path: Segments) -> Self {
        Self::new(method, path, Decode::Envelope(decode_envelope::<T>))
    }

    /// Describes a call whose response body is `T` itself.
    pub(crate) fn bare(method: Method, path: Segments) -> Self {
        Self::new(method, path, Decode::Bare(decode_bare::<T>))
    }
}

impl<T: DeserializeOwned + 'static> Call<Page<T>> {
    /// Describes a paginated `GET` whose response is a [`Page`] of `T`.
    pub(crate) fn page(path: Segments) -> Self {
        Self::new(Method::GET, path, Decode::Page(decode_bare::<Page<T>>))
    }

    /// Describes a paginated `GET` that keeps only `ids`, sent under `key`,
    /// or every row when `ids` is empty.
    ///
    /// With ids, the request sends no paging and the page is cut from the
    /// reply: Bazarr's wanted lists ignore paging then, and its history lists
    /// report a total that counts the other ids' rows too.
    pub(crate) fn page_of_ids<I: Copy + Into<i64>>(
        path: Segments,
        paging: Paging,
        key: &'static str,
        ids: &[I],
    ) -> Self {
        let mut query = Query::new();
        if ids.is_empty() {
            paging.write(&mut query);
            return Self::page(path).query(query);
        }
        query.id_list(key, ids);
        Self::new(Method::GET, path, Decode::cut_page(paging)).query(query)
    }
}

impl Call<()> {
    /// Describes a write whose success response carries no useful body.
    pub(crate) fn empty(method: Method, path: Segments) -> Self {
        Self::new(method, path, Decode::Empty(|_body| Ok(())))
    }
}

impl<T> Call<T> {
    /// Describes a call decoded as `decode` describes.
    pub(crate) fn new(method: Method, path: Segments, decode: Decode<T>) -> Self {
        Self {
            method,
            path,
            query: Vec::new(),
            body: Body::None,
            decode,
            decode_status: None,
            status_error: None,
        }
    }

    /// Keeps this call's wire shape and decodes its response as `decode`
    /// describes instead.
    pub(crate) fn decode_as<U>(self, decode: Decode<U>) -> Call<U> {
        Call {
            method: self.method,
            path: self.path,
            query: self.query,
            body: self.body,
            decode,
            decode_status: self.decode_status,
            status_error: self.status_error,
        }
    }

    /// Sets the query-string pairs, taking them from `query`.
    pub(crate) fn query(mut self, mut query: Query) -> Self {
        self.query = query.build();
        self
    }

    /// Attaches one multipart file part as the body.
    pub(crate) fn multipart(mut self, field: &'static str, upload: SubtitleUpload) -> Self {
        self.body = Body::Multipart { field, upload };
        self
    }

    /// Decodes a `status` response like a success when its body decodes.
    pub(crate) fn decode_status(mut self, status: StatusCode) -> Self {
        self.decode_status = Some(status);
        self
    }

    /// Reports a `status` response as `error` instead of [`Error::Api`].
    pub(crate) fn status_error(mut self, status: StatusCode, error: StatusError) -> Self {
        self.status_error = Some((status, error));
        self
    }
}

/// Decodes `{"data": T}` and returns `T`.
pub(crate) fn decode_envelope<T: DeserializeOwned>(body: &[u8]) -> serde_json::Result<T> {
    serde_json::from_slice::<Envelope<T>>(body).map(|envelope| envelope.data)
}

/// Decodes the whole body as `T`.
fn decode_bare<T: DeserializeOwned>(body: &[u8]) -> serde_json::Result<T> {
    serde_json::from_slice(body)
}

/// Formats an endpoint's path segments as its route template, such as
/// `/api/series`.
pub(crate) struct Route(pub(crate) Segments);

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|segment| write!(f, "/{segment}"))
    }
}
