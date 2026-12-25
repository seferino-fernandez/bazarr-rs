//! Offline tests for the client's real HTTP transport using `wiremock`.
//!
//! Each endpoint's exact request and response decoding are checked in-crate
//! against its request builder; these tests cover what only a real exchange
//! shows: headers, status mapping, multipart encoding, body reads, timeouts,
//! request logging, and proxy selection.

use crate::common::command;
use bazarr_core::error::{ConfigError, TimeoutKind};
use bazarr_core::models::{
    EpisodeId, LibraryQuery, MediaTarget, MovieId, ProfileFilter, ProviderGrabOptions,
    ProviderSubtitle, SeriesId, SeriesSort, SortOrder, SubtitleFlags, SubtitleUpload,
};
use bazarr_core::{BaseUrl, BazarrClient, Config, Error, Method, SecretString};
use std::process::Output;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing_subscriber::fmt::format::FmtSpan;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const API_KEY: &str = "test-key";

fn client_for(base_url: &str) -> BazarrClient {
    let config = Config {
        base_url: BaseUrl::parse(base_url).unwrap(),
        api_key: Some(SecretString::from(API_KEY.to_string())),
        ..Config::default()
    };
    BazarrClient::from_config(&config).unwrap()
}

/// Starts a server that answers every request with `response`.
async fn server_answering(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

/// Returns the one request `server` received.
async fn only_request(server: &MockServer) -> wiremock::Request {
    let mut requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "expected exactly one request");
    requests.pop().unwrap()
}

#[test]
fn missing_api_key_is_rejected() {
    let err = BazarrClient::from_config(&Config::default()).unwrap_err();
    assert!(matches!(err, Error::MissingApiKey));
}

#[test]
fn a_builder_without_an_api_key_is_rejected() {
    let err = BazarrClient::builder().build().unwrap_err();
    assert!(matches!(err, Error::MissingApiKey), "{err:?}");
}

#[test]
fn a_blank_api_key_is_rejected() {
    let err = BazarrClient::builder()
        .api_key(SecretString::from(" \t "))
        .build()
        .unwrap_err();
    assert!(
        matches!(err, Error::Config(ConfigError::BlankApiKey { .. })),
        "{err:?}"
    );
}

#[tokio::test]
async fn an_injected_http_client_still_sends_the_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/system/ping"))
        .and(header("X-API-KEY", API_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"status": "OK"})))
        .mount(&server)
        .await;
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    let client = BazarrClient::builder()
        .base_url(BaseUrl::parse(&server.uri()).unwrap())
        .api_key(SecretString::from(API_KEY))
        .http_client(http)
        .build()
        .unwrap();
    let ping = client.system().ping().await.unwrap();

    assert_eq!(ping.status.as_deref(), Some("OK"));
}

#[tokio::test]
async fn a_raw_request_goes_under_the_base_path_with_the_api_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/bazarr/api/system/status"))
        .and(header("X-API-KEY", API_KEY))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"data": {"bazarr_version": "1.6.2"}})),
        )
        .mount(&server)
        .await;

    let client = client_for(&format!("{}/bazarr", server.uri()));
    let status = client
        .request(Method::GET, ["api", "system", "status"])
        .send::<serde_json::Value>()
        .await
        .unwrap();

    assert_eq!(status["data"]["bazarr_version"], "1.6.2");
}

#[tokio::test]
async fn a_raw_request_sends_its_query_and_form_body() {
    let server = server_answering(ResponseTemplate::new(204)).await;

    client_for(&server.uri())
        .request(Method::POST, ["api", "system", "tasks"])
        .query(&[("taskid", "update series"), ("ids[]", "1")])
        .query(&[("ids[]", "2")])
        .form(&[("action", "run")])
        .send_empty()
        .await
        .unwrap();

    let request = only_request(&server).await;
    assert_eq!(request.url.path(), "/api/system/tasks");
    assert_eq!(
        request.url.query(),
        Some("taskid=update+series&ids%5B%5D=1&ids%5B%5D=2")
    );
    assert_eq!(
        request.headers.get("content-type").unwrap(),
        "application/x-www-form-urlencoded"
    );
    assert_eq!(request.body, b"action=run");
}

#[tokio::test]
async fn a_raw_request_sends_a_json_body() {
    let server = server_answering(ResponseTemplate::new(204)).await;

    client_for(&server.uri())
        .request(Method::POST, ["api", "webhooks", "sonarr"])
        .json(&serde_json::json!({"eventType": "Test"}))
        .send_empty()
        .await
        .unwrap();

    let request = only_request(&server).await;
    assert_eq!(
        request.headers.get("content-type").unwrap(),
        "application/json"
    );
    assert_eq!(request.body, br#"{"eventType":"Test"}"#);
}

#[tokio::test]
async fn a_raw_request_maps_statuses_like_a_typed_call() {
    let server = server_answering(ResponseTemplate::new(401)).await;

    let err = client_for(&server.uri())
        .request(Method::GET, ["api", "system", "status"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();

    assert!(matches!(err, Error::Authentication), "{err:?}");
}

#[tokio::test]
async fn a_raw_request_that_cannot_encode_its_query_sends_nothing() {
    let server = server_answering(ResponseTemplate::new(204)).await;

    let err = client_for(&server.uri())
        .request(Method::GET, ["api", "system", "status"])
        .query(&serde_json::json!(["not", "pairs"]))
        .send_empty()
        .await
        .unwrap_err();

    assert!(
        matches!(err, Error::InvalidInput { field: "query", .. }),
        "{err:?}"
    );
    assert_eq!(server.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn a_raw_response_that_does_not_decode_names_only_the_method() {
    let server = server_answering(ResponseTemplate::new(200).set_body_string("not JSON")).await;

    let err = client_for(&server.uri())
        .request(Method::GET, ["api", "series", "secret-ish"])
        .send::<serde_json::Value>()
        .await
        .unwrap_err();

    let Error::Deserialization { endpoint, .. } = &err else {
        panic!("expected Error::Deserialization, got {err:?}");
    };
    assert_eq!(endpoint.to_string(), "GET (raw request)");
}

#[tokio::test]
async fn api_key_goes_in_a_header_and_never_in_the_url() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/system/ping"))
        .and(header("X-API-KEY", API_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"status": "OK"})))
        .mount(&server)
        .await;

    let ping = client_for(&server.uri()).system().ping().await.unwrap();
    assert_eq!(ping.status.as_deref(), Some("OK"));
    let request = only_request(&server).await;
    assert!(!request.url.as_str().contains(API_KEY), "{}", request.url);
}

#[tokio::test]
async fn user_agent_names_the_crate_and_version() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header(
            "User-Agent",
            concat!("bazarr-rs/", env!("CARGO_PKG_VERSION")),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"status": "OK"})))
        .mount(&server)
        .await;

    client_for(&server.uri()).system().ping().await.unwrap();
}

#[tokio::test]
async fn rate_limit_uses_retry_after() {
    let server =
        server_answering(ResponseTemplate::new(429).insert_header("retry-after", "30")).await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == Duration::from_secs(30)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn rate_limit_with_a_past_retry_after_date_retries_at_once() {
    let server = server_answering(
        ResponseTemplate::new(429).insert_header("retry-after", "Wed, 21 Oct 2015 07:28:00 GMT"),
    )
    .await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(err, Error::RateLimited { retry_after } if retry_after == Duration::ZERO),
        "{err:?}"
    );
}

#[tokio::test]
async fn rate_limit_without_retry_after_defaults_to_sixty_seconds() {
    let server = server_answering(ResponseTemplate::new(429)).await;

    // A write is rate-limited the same way as a read.
    let err = client_for(&server.uri())
        .providers()
        .reset()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::RateLimited { retry_after } if retry_after == Duration::from_mins(1)
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn unauthorized_is_an_authentication_error() {
    let server = server_answering(ResponseTemplate::new(401).set_body_string("nope")).await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Authentication), "{err:?}");
}

#[tokio::test]
async fn forbidden_is_a_forbidden_error() {
    let server = server_answering(ResponseTemplate::new(403).set_body_string("nope")).await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Forbidden), "{err:?}");
}

#[tokio::test]
async fn closed_port_is_a_refused_connection_without_the_url() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);

    let err = client_for(&format!("http://{address}"))
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Http(_)), "{err:?}");
    assert!(!err.outcome_unknown(), "{err:?}");
    let message = err.public_message();
    assert!(message.contains("connection refused"), "{message}");
    assert!(!message.contains("127.0.0.1"), "{message}");
    assert!(!message.contains("/api"), "{message}");
    let chain = format!("{:#}", ChainDisplay(&err));
    assert!(!chain.contains(&address.to_string()), "{chain}");
}

/// Fails every lookup, so a test does not depend on the machine's resolver.
struct FailingResolver;

impl reqwest::dns::Resolve for FailingResolver {
    fn resolve(&self, _name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(std::future::ready(Err("no such host".into())))
    }
}

/// Builds a client for a host that does not resolve.
fn client_without_dns() -> BazarrClient {
    let http = reqwest::Client::builder()
        .dns_resolver(FailingResolver)
        .build()
        .unwrap();
    BazarrClient::builder()
        .base_url(BaseUrl::parse("http://bazarr.example.test").unwrap())
        .api_key(SecretString::from(API_KEY))
        .http_client(http)
        .build()
        .unwrap()
}

#[tokio::test]
async fn an_unresolved_host_is_a_failed_dns_lookup() {
    let err = client_without_dns().system().status().await.unwrap_err();
    assert!(!err.outcome_unknown(), "{err:?}");
    assert_eq!(
        err.public_message(),
        "Bazarr request failed: DNS lookup failed"
    );
}

/// Renders an error and its whole source chain, as `anyhow`'s `{:#}` does.
struct ChainDisplay<'a>(&'a Error);

impl std::fmt::Display for ChainDisplay<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)?;
        let mut source = std::error::Error::source(self.0);
        while let Some(cause) = source {
            write!(f, ": {cause}")?;
            source = cause.source();
        }
        Ok(())
    }
}

#[tokio::test]
async fn redirect_is_not_followed_and_reports_the_target_origin() {
    let target = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": {}})))
        .mount(&target)
        .await;
    let origin = server_answering(
        ResponseTemplate::new(302)
            .insert_header("location", format!("{}/api/system/status", target.uri())),
    )
    .await;

    let err = client_for(&origin.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Redirected { status, location } = &err else {
        panic!("expected a redirect error, got {err:?}");
    };
    assert_eq!(*status, 302);
    assert_eq!(location.as_deref(), Some(target.uri().as_str()));
    assert!(target.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn redirect_without_location_reports_no_target() {
    let server = server_answering(ResponseTemplate::new(301)).await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            Error::Redirected {
                status: 301,
                location: None
            }
        ),
        "{err:?}"
    );
    assert_eq!(
        err.to_string(),
        "Bazarr answered with a redirect (301); check base_url"
    );
}

#[tokio::test]
async fn redirect_target_keeps_only_its_origin() {
    let server = server_answering(
        ResponseTemplate::new(302).insert_header("location", "http://u:p@host/x?apikey=s"),
    )
    .await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Redirected { location, .. } = &err else {
        panic!("expected a redirect error, got {err:?}");
    };
    assert_eq!(location.as_deref(), Some("http://host"));
    assert_eq!(
        err.to_string(),
        "Bazarr answered with a redirect (302 to http://host); check base_url"
    );
}

#[tokio::test]
async fn plain_text_error_body_is_kept_verbatim() {
    let server =
        server_answering(ResponseTemplate::new(500).set_body_string("provider timed out")).await;

    let err = client_for(&server.uri())
        .providers()
        .grab(
            MediaTarget::Movie(MovieId::new(7).unwrap()),
            &ProviderSubtitle {
                provider: "opensubtitles".to_owned(),
                subs_id: "opaque-blob".to_owned(),
            },
            &ProviderGrabOptions::default(),
        )
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "API error (500): provider timed out");
    assert!(
        matches!(
            &err,
            Error::Api(api) if api.status() == 500 && api.message() == "provider timed out"
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn backup_delete_maps_a_400_to_not_found() {
    let server = server_answering(
        ResponseTemplate::new(400)
            .set_body_json(serde_json::json!({"message": "Filename not provided"})),
    )
    .await;

    let err = client_for(&server.uri())
        .backups()
        .delete("missing.zip")
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::NotFound { kind: "backup", id } if id == "missing.zip"),
        "{err:?}"
    );
    assert!(err.is_not_found());
}

#[tokio::test]
async fn backup_delete_passes_other_failures_through_as_api_errors() {
    let server = server_answering(ResponseTemplate::new(500).set_body_string("disk on fire")).await;

    let err = client_for(&server.uri())
        .backups()
        .delete("bazarr_backup.zip")
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api(api) if api.status() == 500 && api.message() == "disk on fire"),
        "{err:?}"
    );
}

#[tokio::test]
async fn json_error_body_shows_its_message() {
    let server = server_answering(
        ResponseTemplate::new(404).set_body_json(serde_json::json!({"message": "not found"})),
    )
    .await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), "API error (404): not found");
}

#[tokio::test]
async fn empty_204_is_success_for_a_write() {
    let server = server_answering(ResponseTemplate::new(204)).await;

    client_for(&server.uri()).backups().create().await.unwrap();
    let request = only_request(&server).await;
    assert_eq!(request.method.as_str(), "POST");
    assert_eq!(request.url.path(), "/api/system/backups");
    assert_eq!(request.url.query(), None);
    assert_eq!(request.body, [] as [u8; 0]);
}

#[tokio::test]
async fn query_pairs_are_url_encoded_in_order() {
    let server = server_answering(
        ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": [], "total": 0})),
    )
    .await;

    client_for(&server.uri())
        .series()
        .list(&LibraryQuery {
            ids: vec![SeriesId::new(1).unwrap(), SeriesId::new(2).unwrap()],
            sort_by: Some(SeriesSort::Title),
            sort_order: Some(SortOrder::Asc),
            profile: Some(ProfileFilter::NoProfile),
            audio_language: Some("Brazilian Portuguese".to_string()),
            tags: vec!["4k".to_string()],
            ..LibraryQuery::default()
        })
        .await
        .unwrap();
    assert_eq!(
        only_request(&server).await.url.query(),
        Some(
            "seriesid%5B%5D=1&seriesid%5B%5D=2&sort_by=title&sort_order=asc\
             &profileid=none&audio_language=Brazilian+Portuguese&tags%5B%5D=4k"
        )
    );
}

#[tokio::test]
async fn upload_sends_one_multipart_file_part_with_query_arguments() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/episodes/subtitles"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.srt");
    std::fs::write(&file, b"Hello subtitle").unwrap();
    let upload = SubtitleUpload::from_path(&file).unwrap();

    client_for(&server.uri())
        .subtitles()
        .upload(
            MediaTarget::Episode {
                series: SeriesId::new(1).unwrap(),
                episode: EpisodeId::new(10).unwrap(),
            },
            "en",
            SubtitleFlags {
                forced: true,
                hi: false,
            },
            upload,
        )
        .await
        .unwrap();
    let request = only_request(&server).await;
    assert_eq!(
        request.url.query(),
        Some("seriesid=1&episodeid=10&language=en&forced=true&hi=false")
    );
    let content_type = request
        .headers
        .get("content-type")
        .map_or_default(|value| value.to_str().unwrap());
    let prefix = "multipart/form-data; boundary=";
    assert!(
        content_type.starts_with(prefix),
        "not a multipart request: {content_type:?}"
    );
    let boundary = content_type.strip_prefix(prefix).unwrap();
    assert_eq!(
        request.body,
        format!(
            "--{boundary}\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"test.srt\"\r\n\
             \r\n\
             Hello subtitle\r\n\
             --{boundary}--\r\n"
        )
        .into_bytes()
    );
}

#[tokio::test]
async fn undecodable_success_body_is_a_decode_error() {
    let server = server_answering(ResponseTemplate::new(200).set_body_string("<html>")).await;

    let err = client_for(&server.uri())
        .system()
        .status()
        .await
        .unwrap_err();
    let Error::Deserialization { endpoint, .. } = &err else {
        panic!("expected Error::Deserialization, got {err:?}");
    };
    assert_eq!(endpoint.to_string(), "GET /api/system/status");
    let shown = err.to_string();
    assert_eq!(
        shown,
        "could not decode the Bazarr response from GET /api/system/status"
    );
    assert!(!err.outcome_unknown(), "a read has no outcome to lose");
}

#[tokio::test]
async fn webhook_test_maps_500_to_api_error() {
    let server =
        server_answering(ResponseTemplate::new(500).set_body_string("Internal Server Error")).await;
    let err = client_for(&server.uri())
        .webhooks()
        .test()
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api(api) if api.status() == 500 && api.message() == "Internal Server Error"),
        "{err:?}"
    );
}

#[tokio::test]
async fn webhook_test_decodes_a_400_result_body_and_keeps_other_400s() {
    let server = server_answering(ResponseTemplate::new(400).set_body_json(
        serde_json::json!({"data": {"success": false, "message": "Failed to test webhook: boom"}}),
    ))
    .await;
    let result = client_for(&server.uri()).webhooks().test().await.unwrap();
    assert_eq!(result.success, Some(false));
    assert_eq!(
        result.message.as_deref(),
        Some("Failed to test webhook: boom")
    );

    let plain_server =
        server_answering(ResponseTemplate::new(400).set_body_string("Bad Request")).await;
    let err = client_for(&plain_server.uri())
        .webhooks()
        .test()
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api(api) if api.status() == 400 && api.message() == "Bad Request"),
        "{err:?}"
    );
}

#[tokio::test]
async fn truncated_body_is_a_transport_error() {
    // Promises 100 bytes of error body, sends 5, then closes the connection.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let stub = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut head = [0_u8; 4096];
        let _read = socket.read(&mut head).await.unwrap();
        socket
            .write_all(b"HTTP/1.1 500 Internal Server Error\r\ncontent-length: 100\r\n\r\nshort")
            .await
            .unwrap();
    });

    let err = client_for(&base_url).system().status().await.unwrap_err();
    stub.await.unwrap();
    assert!(matches!(err, Error::Http(_)), "{err:?}");
    assert!(!err.outcome_unknown(), "a read has no outcome to lose");
}

/// Names the variable that makes a child test run, holding its base URL.
const CHILD_BASE_URL: &str = "BAZARR_CORE_TEST_CHILD_BASE_URL";

/// Sends one request from a fresh process, so the proxy variables the parent
/// test sets are read when the client is built. Does nothing unless a proxy
/// test started it.
#[tokio::test]
#[ignore = "run by the proxy tests in a child process"]
async fn proxy_child() {
    let Ok(base_url) = std::env::var(CHILD_BASE_URL) else {
        return;
    };
    client_for(&base_url).providers().status().await.unwrap();
}

/// Runs the ignored test `name` against `base_url` in a fresh process with
/// only `env` set.
fn child_output(name: &str, base_url: &str, env: &[(&str, &str)]) -> Output {
    let mut child = command(std::env::current_exe().unwrap());
    child.args([name, "--exact", "--ignored", "--nocapture"]);
    child.envs(env.iter().copied());
    child.env(CHILD_BASE_URL, base_url);
    child.output().unwrap()
}

/// Runs [`proxy_child`] against `base_url` with only `env` as proxy settings.
fn run_proxy_child(base_url: &str, env: &[(&str, &str)]) {
    let output = child_output("transport::proxy_child", base_url, env);
    assert!(
        output.status.success(),
        "proxy child failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[tokio::test]
async fn loopback_base_url_bypasses_environment_proxy() {
    // A loopback port nothing listens on, standing in for an unreachable proxy.
    const DEAD_PROXY: &str = "http://127.0.0.1:9";
    let server =
        server_answering(ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": []})))
            .await;

    run_proxy_child(
        &server.uri(),
        &[
            ("HTTP_PROXY", DEAD_PROXY),
            ("http_proxy", DEAD_PROXY),
            ("HTTPS_PROXY", DEAD_PROXY),
            ("https_proxy", DEAD_PROXY),
            ("ALL_PROXY", DEAD_PROXY),
        ],
    );
    assert_eq!(only_request(&server).await.url.path(), "/api/providers");
}

#[tokio::test]
async fn non_loopback_base_url_goes_through_environment_proxy() {
    // The mock stands in for the proxy, so it records the request in absolute
    // form and the target host is visible in its URL. The name never
    // resolves, so this also shows no DNS lookup is needed.
    let proxy =
        server_answering(ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": []})))
            .await;
    let proxy_uri = proxy.uri();

    run_proxy_child(
        "http://bazarr.invalid:6767",
        &[("HTTP_PROXY", &proxy_uri), ("http_proxy", &proxy_uri)],
    );
    let request = only_request(&proxy).await;
    assert_eq!(request.url.host_str(), Some("bazarr.invalid"));
    assert_eq!(request.url.path(), "/api/providers");
}

/// Builds a client in a fresh process, so the certificate and proxy variables
/// the parent test sets are read. Does nothing unless the certificate test
/// started it.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "run by the certificate test in a child process"]
fn build_child() {
    let Ok(base_url) = std::env::var(CHILD_BASE_URL) else {
        return;
    };
    let _client = client_for(&base_url);
}

/// Without CA certificates a client that loads them cannot be built, which
/// shows which clients load them. Only Linux reads `SSL_CERT_FILE`.
#[cfg(target_os = "linux")]
#[test]
fn ca_certificates_are_loaded_only_when_a_request_may_use_tls() {
    const PROXY: &str = "https://proxy.invalid:3128";
    const REMOTE: &str = "http://bazarr.invalid:6767";

    let loads_certificates = |base_url: &str, proxy: Option<(&str, &str)>| {
        let mut env = vec![("SSL_CERT_FILE", "/nonexistent/ca.pem")];
        env.extend(proxy);
        let output = child_output("transport::build_child", base_url, &env);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            stderr.contains("cause: Builder"),
            !output.status.success(),
            "{base_url} with {proxy:?}: {stderr}"
        );
        !output.status.success()
    };

    for (base_url, proxy) in [
        ("http://localhost:6767", None),
        ("http://127.0.0.1:6767", None),
        // A proxy is ignored for a loopback address.
        ("http://127.0.0.1:6767", Some(("HTTP_PROXY", PROXY))),
        (REMOTE, None),
        (REMOTE, Some(("HTTP_PROXY", ""))),
        // Not consulted for an `http` URL.
        (REMOTE, Some(("HTTPS_PROXY", PROXY))),
    ] {
        assert!(
            !loads_certificates(base_url, proxy),
            "{base_url} with {proxy:?} needs no certificates"
        );
    }
    for (base_url, proxy) in [
        ("https://localhost:6767", None),
        ("https://bazarr.invalid", None),
        (REMOTE, Some(("HTTP_PROXY", PROXY))),
        (REMOTE, Some(("http_proxy", PROXY))),
        (REMOTE, Some(("ALL_PROXY", PROXY))),
        (REMOTE, Some(("all_proxy", PROXY))),
    ] {
        assert!(
            loads_certificates(base_url, proxy),
            "{base_url} with {proxy:?} needs certificates"
        );
    }
}

/// Bazarr compresses its responses with gzip, and only for a client that says
/// it accepts them.
#[tokio::test]
async fn a_gzip_response_is_asked_for_and_decoded() {
    // `{"status": "OK"}`, compressed.
    const BODY: &[u8] = &[
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xff, 0xab, 0x56, 0x2a, 0x2e, 0x49,
        0x2c, 0x29, 0x2d, 0x56, 0xb2, 0x52, 0x50, 0xf2, 0xf7, 0x56, 0xaa, 0x05, 0x00, 0x26, 0xeb,
        0x17, 0xbc, 0x10, 0x00, 0x00, 0x00,
    ];
    let server = server_answering(
        ResponseTemplate::new(200)
            .insert_header("content-encoding", "gzip")
            .set_body_raw(BODY, "application/json"),
    )
    .await;

    let ping = client_for(&server.uri()).system().ping().await.unwrap();

    assert_eq!(ping.status.as_deref(), Some("OK"));
    assert_eq!(
        only_request(&server).await.headers["accept-encoding"],
        "gzip"
    );
}

/// Returns the API error a ping gets from a server answering `response`.
async fn api_error_for(response: ResponseTemplate) -> bazarr_core::ApiError {
    let server = server_answering(response).await;
    let result = client_for(&server.uri()).system().ping().await;
    let Err(Error::Api(api)) = result else {
        panic!("expected Error::Api, got {result:?}");
    };
    api
}

#[tokio::test]
async fn oversized_error_body_is_capped_and_marked_with_an_ellipsis() {
    let api =
        api_error_for(ResponseTemplate::new(500).set_body_string("x".repeat(64 * 1024))).await;
    assert_eq!(api.status(), 500);
    assert!(
        api.message().len() <= 8192 + '…'.len_utf8(),
        "{}",
        api.message().len()
    );
    assert!(api.message().ends_with('…'));
}

#[tokio::test]
async fn error_message_masks_the_configured_api_key() {
    let api = api_error_for(
        ResponseTemplate::new(400)
            .set_body_json(serde_json::json!({"message": "bad key test-key"})),
    )
    .await;
    assert_eq!(api.status(), 400);
    assert!(api.message().contains("********"), "{}", api.message());
    assert!(!api.message().contains(API_KEY), "{}", api.message());
}

#[tokio::test]
async fn error_message_comes_from_detail_or_nested_error_message() {
    let detail =
        api_error_for(ResponseTemplate::new(400).set_body_json(serde_json::json!({"detail": "x"})))
            .await;
    assert_eq!(detail.message(), "x");
    let nested = api_error_for(
        ResponseTemplate::new(502).set_body_json(serde_json::json!({"error": {"message": "y"}})),
    )
    .await;
    assert_eq!(nested.message(), "y");
    assert_eq!(nested.status(), 502);
}

#[tokio::test]
async fn truncated_success_body_is_read_even_for_an_empty_decoder() {
    // Promises 100 bytes of success body, sends 5, then closes the connection.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let stub = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut head = [0_u8; 4096];
        let _read = socket.read(&mut head).await.unwrap();
        socket
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 100\r\n\r\nshort")
            .await
            .unwrap();
    });

    let error = client_for(&base_url).logs().clear().await.unwrap_err();
    stub.await.unwrap();
    assert!(matches!(error, Error::Http(_)), "{error:?}");
    assert!(error.outcome_unknown(), "{error:?}");
}

#[tokio::test]
async fn a_dot_dot_segment_is_rejected_before_any_request() {
    let server = server_answering(ResponseTemplate::new(204)).await;
    let error = client_for(&server.uri())
        .request(Method::GET, ["api", "..", "system"])
        .send_empty()
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::InvalidInput { field: "path", .. }),
        "{error:?}"
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

/// Builds a client for `server` with the given request and transfer
/// timeouts.
fn client_with_timeouts(
    server: &MockServer,
    timeout: Duration,
    transfer_timeout: Duration,
) -> BazarrClient {
    BazarrClient::builder()
        .base_url(BaseUrl::parse(&server.uri()).unwrap())
        .api_key(SecretString::from(API_KEY))
        .timeout(timeout)
        .transfer_timeout(transfer_timeout)
        .build()
        .unwrap()
}

/// Uploads a small subtitle for an episode through `client`.
async fn upload_a_subtitle(client: &BazarrClient) -> bazarr_core::Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.srt");
    std::fs::write(&file, b"hello").unwrap();
    client
        .subtitles()
        .upload(
            MediaTarget::Episode {
                series: SeriesId::new(1).unwrap(),
                episode: EpisodeId::new(10).unwrap(),
            },
            "en",
            SubtitleFlags::default(),
            SubtitleUpload::from_path(&file).unwrap(),
        )
        .await
}

#[tokio::test]
async fn a_response_slower_than_the_request_timeout_is_a_request_timeout() {
    let server =
        server_answering(ResponseTemplate::new(204).set_delay(Duration::from_millis(500))).await;
    let client = client_with_timeouts(&server, Duration::from_millis(100), Duration::from_secs(5));
    let error = client.system().ping().await.unwrap_err();
    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: TimeoutKind::Request,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(!error.outcome_unknown(), "a read has no outcome to lose");
}

#[tokio::test]
async fn an_upload_slower_than_the_transfer_timeout_is_a_transfer_timeout() {
    let server =
        server_answering(ResponseTemplate::new(204).set_delay(Duration::from_millis(500))).await;
    let client = client_with_timeouts(&server, Duration::from_secs(5), Duration::from_millis(100));
    let error = upload_a_subtitle(&client).await.unwrap_err();
    assert!(
        matches!(
            error,
            Error::Timeout {
                kind: TimeoutKind::Transfer,
                ..
            }
        ),
        "{error:?}"
    );
    assert!(error.outcome_unknown(), "Bazarr may have kept the upload");
}

#[tokio::test]
async fn an_upload_runs_under_the_transfer_timeout_not_the_request_timeout() {
    let server =
        server_answering(ResponseTemplate::new(204).set_delay(Duration::from_millis(300))).await;
    let client = client_with_timeouts(&server, Duration::from_millis(100), Duration::from_secs(5));
    upload_a_subtitle(&client).await.unwrap();
}

/// Collects formatted log output in memory.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    fn lines(&self) -> Vec<String> {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&bytes)
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Reads a subtitle's cues from a server answering `status` and returns the
/// library's debug output, with one line for each span opened.
async fn logged_lines(status: u16) -> Vec<String> {
    let server = server_answering(
        ResponseTemplate::new(status).set_body_string(r#"{"data": "secret cue"}"#),
    )
    .await;
    logged_by(async || {
        client_for(&server.uri())
            .subtitles()
            .contents("/tv/secret show.srt")
            .await
    })
    .await
}

/// Runs `call` and returns the lines it logged at debug level.
async fn logged_by<T>(call: impl AsyncFnOnce() -> T) -> Vec<String> {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter("bazarr_core=debug")
        .with_span_events(FmtSpan::NEW)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let _result = call().await;
    captured.lines()
}

#[tokio::test]
async fn a_request_logs_one_span_with_its_route_and_an_elapsed_time() {
    let lines = logged_lines(200).await;
    let opened: Vec<_> = lines
        .iter()
        .filter(|line| line.ends_with(": new"))
        .collect();
    assert_eq!(opened.len(), 1, "{lines:#?}");
    assert!(
        opened[0].contains("execute{method=GET route=/api/subtitles/contents}"),
        "{lines:#?}"
    );
    let events: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("elapsed_ms="))
        .collect();
    assert_eq!(events.len(), 1, "{lines:#?}");
    assert!(events[0].contains("status=200"), "{lines:#?}");
}

#[tokio::test]
async fn no_log_line_holds_the_query_the_url_or_the_body() {
    for status in [200, 500] {
        let lines = logged_lines(status).await;
        assert_ne!(lines, Vec::<String>::new());
        for line in &lines {
            assert!(!line.contains('?'), "{line}");
            assert!(!line.contains("secret"), "{line}");
            assert!(!line.contains("127.0.0.1"), "{line}");
        }
    }
}

#[tokio::test]
async fn a_raw_request_logs_a_label_instead_of_its_path() {
    let server = server_answering(ResponseTemplate::new(204)).await;
    let lines = logged_by(async || {
        client_for(&server.uri())
            .request(Method::GET, ["api", "secret show"])
            .send_empty()
            .await
    })
    .await;
    assert!(
        lines
            .iter()
            .any(|line| line.contains("execute{method=GET route=raw}")),
        "{lines:#?}"
    );
    assert!(!lines.concat().contains("secret"), "{lines:#?}");
}

#[tokio::test]
async fn a_response_that_does_not_decode_logs_why() {
    let lines = logged_lines(200).await;
    assert!(
        lines.iter().any(|line| line.contains(
            "error=could not decode the Bazarr response from GET /api/subtitles/contents \
             cause=invalid type: string, expected a sequence at line 1 column 21"
        )),
        "{lines:#?}"
    );
}

#[tokio::test]
async fn a_transport_failure_logs_its_whole_cause() {
    let lines = logged_by(async || client_without_dns().system().ping().await).await;
    let logged = lines.concat();
    assert!(
        logged.contains("error=Bazarr request failed: DNS lookup failed cause="),
        "{lines:#?}"
    );
    assert!(logged.contains(": no such host elapsed_ms="), "{lines:#?}");
    assert!(!logged.contains("bazarr.example.test"), "{lines:#?}");
}

#[tokio::test]
async fn a_failed_request_logs_its_public_message_and_an_elapsed_time() {
    let lines = logged_lines(401).await;
    let events: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("elapsed_ms="))
        .collect();
    assert_eq!(events.len(), 1, "{lines:#?}");
    assert!(
        events[0].contains("error=Bazarr rejected the API key (401)"),
        "{lines:#?}"
    );
}
