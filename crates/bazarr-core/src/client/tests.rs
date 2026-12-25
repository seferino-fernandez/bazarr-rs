//! How the client maps each response status to an output or an error,
//! checked through the in-memory transport.

use crate::Error;
use crate::models::JobId;
use crate::testing::fixtures::{SYSTEM_PING, WEBHOOK_TEST_RAISED};
use crate::testing::{Canned, InMemory};
use reqwest::{Method, StatusCode};
use std::assert_matches;
use std::time::Duration;

const PING: &str = "/api/system/ping";
const WEBHOOK_TEST: &str = "/api/system/webhooks/test";
const BACKUPS: &str = "/api/system/backups";

/// Answers `GET /api/system/ping` with `status` and `body` and returns the
/// error the ping fails with.
async fn ping_error(status: StatusCode, body: &str) -> Error {
    let upstream = InMemory::new();
    upstream.respond(Method::GET, PING, Canned::status(status, body));
    upstream.client().system().ping().await.unwrap_err()
}

#[tokio::test]
async fn a_success_body_decodes_as_the_endpoint_output() {
    let upstream = InMemory::new();
    upstream.respond(Method::GET, PING, Canned::ok(SYSTEM_PING));
    upstream.client().system().ping().await.unwrap();
}

/// A status, the body sent with it, and whether an error is the one it maps to.
type Row = (StatusCode, &'static str, fn(&Error) -> bool);

#[tokio::test]
async fn each_failure_status_maps_to_its_error() {
    let rows: [Row; 7] = [
        (StatusCode::MOVED_PERMANENTLY, "", |error| {
            matches!(
                error,
                Error::Redirected {
                    status: 301,
                    location: None
                }
            )
        }),
        (StatusCode::UNAUTHORIZED, "", |error| {
            matches!(error, Error::Authentication { .. })
        }),
        (StatusCode::FORBIDDEN, "", |error| {
            matches!(error, Error::Forbidden { .. })
        }),
        (
            StatusCode::TOO_MANY_REQUESTS,
            "",
            |error| matches!(error, Error::RateLimited { retry_after, .. } if *retry_after == Duration::from_mins(1)),
        ),
        (StatusCode::NOT_FOUND, "missing", |error| {
            error.is_not_found()
                && matches!(error, Error::Api(api) if api.status() == 404 && api.message() == "missing")
        }),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "starting",
            |error| matches!(error, Error::Api(api) if api.status() == 503 && api.message() == "starting"),
        ),
        (
            StatusCode::OK,
            "not JSON",
            |error| matches!(error, Error::Deserialization { endpoint, .. } if endpoint.to_string() == "GET /api/system/ping"),
        ),
    ];
    for (status, body, expected) in rows {
        let error = ping_error(status, body).await;
        assert!(expected(&error), "{status}: {error:?}");
    }
}

/// Answers `route` with each of `responses` in turn.
fn answering(method: &Method, route: &'static str, responses: Vec<Canned>) -> InMemory {
    let upstream = InMemory::new();
    for response in responses {
        upstream.respond(method.clone(), route, response);
    }
    upstream
}

#[tokio::test]
async fn a_decoded_failure_status_returns_its_body_and_any_other_body_is_an_api_error() {
    let upstream = answering(
        &Method::POST,
        WEBHOOK_TEST,
        vec![
            Canned::status(StatusCode::BAD_REQUEST, WEBHOOK_TEST_RAISED),
            Canned::status(StatusCode::BAD_REQUEST, "Bad Request"),
            Canned::status(StatusCode::INTERNAL_SERVER_ERROR, WEBHOOK_TEST_RAISED),
        ],
    );
    let client = upstream.client();
    let result = client.webhooks().test().await.unwrap();
    assert_eq!(result.success, Some(false));
    let plain = client.webhooks().test().await.unwrap_err();
    assert_matches!(
        &plain,
        Error::Api(api) if api.status() == 400 && api.message() == "Bad Request"
    );
    let server_error = client.webhooks().test().await.unwrap_err();
    assert_matches!(
        &server_error,
        Error::Api(api) if api.status() == 500
    );
}

#[tokio::test]
async fn a_gateway_failure_leaves_only_a_write_unknown() {
    for status in [StatusCode::BAD_GATEWAY, StatusCode::GATEWAY_TIMEOUT] {
        let upstream = answering(&Method::DELETE, BACKUPS, vec![Canned::status(status, "")]);
        let write = upstream.client().backups().delete("a.zip").await;
        assert!(write.unwrap_err().outcome_unknown(), "{status}");
        assert!(!ping_error(status, "").await.outcome_unknown(), "{status}");
    }
}

#[tokio::test]
async fn every_refused_request_keeps_bazarrs_text() {
    for status in [400, 401, 403, 404, 429, 500] {
        let status = StatusCode::from_u16(status).unwrap();
        let error = ping_error(status, "from Bazarr").await;
        let response = error.response().unwrap();
        assert_eq!(response.status(), status.as_u16());
        assert_eq!(response.message(), "from Bazarr", "{status}");
    }
}

#[tokio::test]
async fn deleting_a_job_that_is_not_pending_says_so_and_keeps_bazarrs_text() {
    // Bazarr answers with this text for every job outside its pending queue.
    let upstream = answering(
        &Method::DELETE,
        "/api/system/jobs",
        vec![Canned::status(
            StatusCode::BAD_REQUEST,
            r#""Job ID not provided""#,
        )],
    );
    let job = JobId::new(5).unwrap();
    let error = upstream.client().jobs().delete(job).await.unwrap_err();
    assert_eq!(error.to_string(), "job 5 is not pending or does not exist");
    let response = error.response().unwrap();
    assert_eq!(response.message(), "Job ID not provided");
}

#[tokio::test]
async fn a_mapped_status_becomes_its_own_error_and_other_statuses_stay_api_errors() {
    let upstream = answering(
        &Method::DELETE,
        BACKUPS,
        vec![
            Canned::status(StatusCode::BAD_REQUEST, ""),
            Canned::status(StatusCode::INTERNAL_SERVER_ERROR, "disk full"),
        ],
    );
    let client = upstream.client();
    let missing = client.backups().delete("nightly.zip").await.unwrap_err();
    assert_matches!(
        &missing,
        Error::BackupNotDeleted { filename, .. } if filename == "nightly.zip"
    );
    let server_error = client.backups().delete("nightly.zip").await.unwrap_err();
    assert_matches!(
        &server_error,
        Error::Api(api) if api.status() == 500 && api.message() == "disk full"
    );
}
