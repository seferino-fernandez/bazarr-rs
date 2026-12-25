use crate::call::Body;
use crate::call::Route;
use crate::transport::{Incoming, Outgoing, Target, Transport};
use crate::{BaseUrl, BazarrClient, Result};
use reqwest::{Method, StatusCode};
use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Records requests and answers them with responses registered by method and
/// route template, such as `GET /api/series`.
///
/// A raw [`Request`](crate::Request) has no route template, so it is
/// answered with 404 and not recorded.
///
/// Clones and clients share the same response queues and request history.
#[derive(Debug, Clone, Default)]
pub struct InMemory {
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    responses: HashMap<(Method, String), Responses>,
    requests: Vec<Recorded>,
}

/// Holds the responses registered for one method and route.
#[derive(Debug, Default)]
struct Responses {
    /// Holds the responses not served yet, in registration order.
    pending: VecDeque<Canned>,
    /// Holds the response served last, which repeats while none is pending.
    last: Option<Canned>,
}

impl Responses {
    /// Returns the response to the next request.
    fn serve(&mut self) -> Option<Canned> {
        if let Some(response) = self.pending.pop_front() {
            self.last = Some(response);
        }
        self.last.clone()
    }
}

impl InMemory {
    /// Creates an adapter with no responses or recorded requests.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a response for `method` on `route`, such as `"/api/series"`.
    ///
    /// Responses are served in registration order, and the last response
    /// repeats until another is registered.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_core::Method;
    /// use bazarr_core::testing::{Canned, InMemory};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
    /// let upstream = InMemory::new();
    /// upstream.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    /// upstream.client().logs().clear().await?;
    /// assert_eq!(upstream.requests()[0].route, "/api/system/logs");
    /// # Ok::<(), bazarr_core::Error>(())
    /// # })?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn respond(&self, method: Method, route: &'static str, response: Canned) {
        self.state()
            .responses
            .entry((method, route.to_owned()))
            .or_default()
            .pending
            .push_back(response);
    }

    /// Creates a client sharing this adapter's responses and request history.
    pub fn client(&self) -> BazarrClient {
        BazarrClient::from_transport(Box::new(self.clone()), in_memory_base(), None)
    }

    /// Returns a snapshot of requests in arrival order.
    pub fn requests(&self) -> Vec<Recorded> {
        self.state().requests.clone()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Transport for InMemory {
    fn execute(
        &self,
        outgoing: Outgoing,
    ) -> Pin<Box<dyn Future<Output = Result<Incoming>> + Send + '_>> {
        Box::pin(async move {
            let Outgoing { method, target } = outgoing;
            let Target::Call { path, query, body } = target else {
                return Ok(Incoming {
                    status: StatusCode::NOT_FOUND,
                    url: in_memory_base().endpoint(&[])?,
                    retry_after: None,
                    location: None,
                    body: "no canned response for a raw request".into(),
                });
            };
            let mut url = in_memory_base().endpoint(path)?;
            if !query.is_empty() {
                url.query_pairs_mut()
                    .extend_pairs(query.iter().map(|(key, value)| (*key, value)));
            }
            let body = match body {
                Body::None => RecordedBody::None,
                Body::Multipart { field, upload } => {
                    let (filename, bytes) = upload.into_contents()?;
                    RecordedBody::Multipart {
                        field,
                        filename,
                        bytes,
                    }
                }
            };
            let query = query
                .into_iter()
                .map(|(key, value)| (key, value.into_owned()))
                .collect();
            let route = Route(path).to_string();
            let mut state = self.state();
            let key = (method.clone(), route.clone());
            state.requests.push(Recorded {
                method,
                route,
                query,
                body,
            });
            let response = state
                .responses
                .get_mut(&key)
                .and_then(Responses::serve)
                .unwrap_or_else(|| {
                    Canned::status(
                        StatusCode::NOT_FOUND,
                        format!("no canned response for {} {}", key.0, key.1),
                    )
                });
            Ok(Incoming {
                status: response.status,
                url,
                retry_after: response.retry_after,
                location: None,
                body: response.body.into(),
            })
        })
    }
}

/// Returns the base URL in-memory requests are recorded against.
fn in_memory_base() -> BaseUrl {
    #[expect(clippy::expect_used, reason = "the literal is a valid HTTP base URL")]
    BaseUrl::parse("http://in-memory.invalid").expect("valid in-memory base URL")
}

/// Supplies a response status, body, and optional retry delay.
#[derive(Debug, Clone)]
pub struct Canned {
    status: StatusCode,
    body: Vec<u8>,
    retry_after: Option<Duration>,
}

impl Canned {
    /// Answers with 204 and an empty body.
    pub fn no_content() -> Self {
        Self::status(StatusCode::NO_CONTENT, Vec::new())
    }

    /// Answers with 200 and `body`, such as a recorded
    /// [`fixtures`](super::fixtures) body.
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self::status(StatusCode::OK, body)
    }

    /// Answers with 200 and the serialized JSON value.
    pub fn json(value: &serde_json::Value) -> Self {
        Self::status(StatusCode::OK, value.to_string().into_bytes())
    }

    /// Answers with the given status and body bytes.
    pub fn status(status: StatusCode, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            body: body.into(),
            retry_after: None,
        }
    }

    /// Sets the retry delay reported by a rate-limit response.
    #[must_use]
    pub fn retry_after(mut self, secs: u64) -> Self {
        self.retry_after = Some(Duration::from_secs(secs));
        self
    }
}

/// Records the wire representation of one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// Contains the HTTP method.
    pub method: Method,
    /// Contains the route template the request was sent to, such as
    /// `/api/series`.
    pub route: String,
    /// Contains query pairs in their original order.
    pub query: Vec<(&'static str, String)>,
    /// Contains the request body before transport encoding.
    pub body: RecordedBody,
}

/// Records the body before multipart encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordedBody {
    /// Sends no body.
    None,
    /// Sends one multipart file part.
    Multipart {
        /// Names the form field.
        field: &'static str,
        /// Names the uploaded file.
        filename: String,
        /// Contains the uploaded bytes.
        bytes: Vec<u8>,
    },
}

/// Runs a typed core call and returns the single request it made.
///
/// The fresh adapter has no canned responses, so it answers with 404. The
/// call's result is ignored; a decoding or API error does not prevent capture.
///
/// # Examples
///
/// ```
/// use bazarr_core::Method;
/// use bazarr_core::testing::request_of;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # tokio::runtime::Builder::new_current_thread().build()?.block_on(async {
/// let recorded = request_of(async |client| client.system().ping().await).await;
/// assert_eq!(recorded.method, Method::GET);
/// assert_eq!(recorded.route, "/api/system/ping");
/// # });
/// # Ok(())
/// # }
/// ```
///
/// # Panics
///
/// Panics if the call records zero requests or more than one request.
pub async fn request_of<R>(call: impl AsyncFnOnce(&BazarrClient) -> R) -> Recorded {
    let adapter = InMemory::new();
    let client = adapter.client();
    let _result = call(&client).await;
    let mut requests = adapter.requests();
    assert_eq!(requests.len(), 1, "expected exactly one request");
    requests.remove(0)
}
