use super::*;
use crate::test_support::fixture;
use crate::{
    Error, models::EpisodeId, models::MediaTarget, models::SeriesId, models::SubtitleFlags,
    models::SubtitleUpload,
};
use reqwest::{Method, StatusCode};
use std::assert_matches;
use std::time::Duration;

#[tokio::test]
async fn records_upload_and_request_of_returns_the_same_request() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.srt");
    let bytes = b"1\n00:00:01,000 --> 00:00:02,000\nHello\n";
    std::fs::write(&path, bytes).unwrap();
    let upload = SubtitleUpload::from_path(&path).unwrap();
    let target = MediaTarget::Episode {
        series: SeriesId::new(1).unwrap(),
        episode: EpisodeId::new(10).unwrap(),
    };
    let flags = SubtitleFlags {
        forced: true,
        hi: false,
    };
    let adapter = InMemory::new();
    adapter.respond(
        Method::POST,
        "/api/episodes/subtitles",
        Canned::no_content(),
    );
    adapter
        .client()
        .subtitles()
        .upload(target, "en", flags, upload)
        .await
        .unwrap();

    let recorded = Recorded {
        method: Method::POST,
        route: "/api/episodes/subtitles".to_owned(),
        query: [
            ("seriesid", "1"),
            ("episodeid", "10"),
            ("language", "en"),
            ("forced", "true"),
            ("hi", "false"),
        ]
        .map(|(key, value)| (key, value.to_owned()))
        .into(),
        body: RecordedBody::Multipart {
            field: "file",
            filename: "test.srt".to_owned(),
            bytes: Vec::from(bytes.as_slice()),
        },
    };
    assert_eq!(adapter.requests(), vec![recorded.clone()]);
    assert_eq!(
        request_of(async |client| {
            let reopened = SubtitleUpload::from_path(&path).unwrap();
            client
                .subtitles()
                .upload(target, "en", flags, reopened)
                .await
        })
        .await,
        recorded
    );
}

#[tokio::test]
async fn responses_are_ordered_per_route_and_the_last_repeats() {
    let adapter = InMemory::new();
    adapter.respond(
        Method::GET,
        "/api/system/ping",
        Canned::status(StatusCode::SERVICE_UNAVAILABLE, "starting"),
    );
    adapter.respond(
        Method::GET,
        "/api/system/ping",
        Canned::status(StatusCode::OK, fixture("system_ping")),
    );
    let clone = adapter.clone();
    clone.respond(Method::DELETE, "/api/system/logs", Canned::no_content());
    let client = adapter.client();
    let cloned_client = client.clone();
    assert_matches!(
        client.system().ping().await,
        Err(Error::Api(api)) if api.status() == 503 && api.message() == "starting"
    );
    cloned_client.logs().clear().await.unwrap();
    assert_eq!(
        clone
            .client()
            .system()
            .ping()
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("OK")
    );
    assert_eq!(
        cloned_client
            .system()
            .ping()
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("OK")
    );
    assert_eq!(
        adapter
            .requests()
            .iter()
            .map(|request| (request.method.clone(), request.route.clone()))
            .collect::<Vec<_>>(),
        [
            (Method::GET, "/api/system/ping"),
            (Method::DELETE, "/api/system/logs"),
            (Method::GET, "/api/system/ping"),
            (Method::GET, "/api/system/ping"),
        ]
        .map(|(method, route)| (method, route.to_owned()))
    );
    assert_eq!(adapter.requests(), clone.requests());

    // Returned history is a snapshot; mutating it cannot change shared state.
    let mut snapshot = adapter.requests();
    snapshot.clear();
    assert_eq!(adapter.requests().len(), 4);
}

#[tokio::test]
async fn a_response_registered_between_requests_answers_the_next_one() {
    let adapter = InMemory::new();
    let client = adapter.client();
    for delay in [7, 8] {
        adapter.respond(
            Method::GET,
            "/api/system/ping",
            Canned::status(StatusCode::TOO_MANY_REQUESTS, Vec::new()).retry_after(delay),
        );
        for _repeat in 0..2 {
            let error = client.system().ping().await.unwrap_err();
            assert_matches!(
                error,
                Error::RateLimited { retry_after, .. } if retry_after == Duration::from_secs(delay),
                "{delay}"
            );
        }
    }
}

#[tokio::test]
async fn missing_response_records_the_request_and_returns_404() {
    let adapter = InMemory::new();
    let error = adapter.client().system().ping().await.unwrap_err();
    assert_matches!(
        error,
        Error::Api(api) if api.status() == 404 && api.message() == "no canned response for GET /api/system/ping"
    );
    assert_eq!(
        adapter.requests(),
        vec![Recorded {
            method: Method::GET,
            route: "/api/system/ping".to_owned(),
            query: Vec::new(),
            body: RecordedBody::None,
        }]
    );
    assert_eq!(
        request_of(async |client| client.system().ping().await).await,
        adapter.requests()[0]
    );
}

#[tokio::test]
async fn rate_limit_uses_canned_retry_after_and_default() {
    let adapter = InMemory::new();
    adapter.respond(
        Method::GET,
        "/api/system/ping",
        Canned::status(StatusCode::TOO_MANY_REQUESTS, "slow down").retry_after(7),
    );
    adapter.respond(
        Method::GET,
        "/api/system/ping",
        Canned::status(StatusCode::TOO_MANY_REQUESTS, Vec::new()),
    );
    let client = adapter.client();
    assert_matches!(
        client.system().ping().await,
        Err(Error::RateLimited { retry_after, .. }) if retry_after == Duration::from_secs(7)
    );
    assert_matches!(
        client.system().ping().await,
        Err(Error::RateLimited { retry_after, .. }) if retry_after == Duration::from_mins(1)
    );
}

#[tokio::test]
async fn json_response_decodes_and_empty_decoder_ignores_bytes() {
    let adapter = InMemory::new();
    let ping = serde_json::from_slice(&fixture("system_ping")).unwrap();
    adapter.respond(Method::GET, "/api/system/ping", Canned::json(&ping));
    assert_eq!(
        adapter
            .client()
            .system()
            .ping()
            .await
            .unwrap()
            .status
            .as_deref(),
        Some("OK")
    );
    adapter.respond(
        Method::DELETE,
        "/api/system/logs",
        Canned::status(StatusCode::OK, "ignored body"),
    );
    adapter.client().logs().clear().await.unwrap();
}

#[tokio::test]
async fn decode_error_names_the_route() {
    let adapter = InMemory::new();
    adapter.respond(
        Method::GET,
        "/api/subtitles/contents",
        Canned::status(StatusCode::OK, "not JSON"),
    );
    let error = adapter
        .client()
        .subtitles()
        .contents("/tv/a b.en.srt")
        .await
        .unwrap_err();
    let Error::Deserialization { endpoint, .. } = error else {
        panic!("expected decode error, got {error:?}")
    };
    assert_eq!(endpoint.to_string(), "GET /api/subtitles/contents");
}

#[tokio::test]
#[should_panic(expected = "expected exactly one request")]
async fn request_of_rejects_zero_requests() {
    request_of(async |_client| ()).await;
}

#[tokio::test]
#[should_panic(expected = "expected exactly one request")]
async fn request_of_rejects_multiple_requests() {
    request_of(async |client| {
        let _first = client.system().ping().await;
        client.system().ping().await
    })
    .await;
}
