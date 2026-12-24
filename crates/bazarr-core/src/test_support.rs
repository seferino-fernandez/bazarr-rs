use crate::call::Body;
use crate::call::Call;
use crate::call::DecodeKind;
use crate::call::Segments;
use crate::call::StatusError;
use crate::models::{EpisodeId, EpisodeSelector, SeriesId};
use crate::wire::Pairs;
use reqwest::Method;
use reqwest::StatusCode;

/// Holds the wire-visible parts of a [`Call`], without its decoder.
#[derive(Debug, PartialEq)]
pub(crate) struct Wire {
    pub(crate) method: Method,
    pub(crate) path: Segments,
    pub(crate) query: Pairs,
    pub(crate) body: WireBody,
    pub(crate) decode: DecodeKind,
    pub(crate) decode_status: Option<StatusCode>,
    pub(crate) status_error: Option<(StatusCode, StatusError)>,
}

/// Holds a request body with an upload's file read into memory, so bodies
/// compare by content.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WireBody {
    None,
    Multipart {
        field: &'static str,
        filename: String,
        bytes: Vec<u8>,
    },
}

impl From<Body> for WireBody {
    fn from(body: Body) -> Self {
        match body {
            Body::None => Self::None,
            Body::Multipart { field, upload } => {
                let (filename, bytes) = upload.into_contents().unwrap();
                Self::Multipart {
                    field,
                    filename,
                    bytes,
                }
            }
        }
    }
}

/// Takes the wire-visible parts of a built request.
pub(crate) fn wire<T>(request: Call<T>) -> Wire {
    Wire {
        method: request.method,
        path: request.path,
        query: request.query,
        body: WireBody::from(request.body),
        decode: request.decode.kind(),
        decode_status: request.decode_status,
        status_error: request.status_error,
    }
}

/// Builds an episode selector from raw series and episode ids.
pub(crate) fn episodes(series_ids: &[u32], episode_ids: &[u32]) -> EpisodeSelector {
    EpisodeSelector::from_parts(
        series_ids
            .iter()
            .copied()
            .map(|id| SeriesId::new(id).unwrap())
            .collect(),
        episode_ids
            .iter()
            .copied()
            .map(|id| EpisodeId::new(id).unwrap())
            .collect(),
    )
    .unwrap()
}

/// Reads a recorded Bazarr response body from `tests/fixtures/v1.6.2/`.
pub(crate) fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/v1.6.2/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|err| panic!("read {path}: {err}"))
}

/// Decodes a fixture with the request's own decoder.
pub(crate) fn decode<T>(request: &Call<T>, name: &str) -> T {
    request
        .decode
        .apply(&fixture(name))
        .unwrap_or_else(|err| panic!("decode {name}: {err}"))
}
