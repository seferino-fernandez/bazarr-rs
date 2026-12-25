use super::*;
use crate::models::JobId;
use reqwest::Method;
use secrecy::SecretString;
use std::borrow::Cow;
use std::error::Error as _;
use std::time::Duration;

const API_KEY: &str = "test-key";
const SECRET_URL: &str = "http://u:p@host/x?apikey=test-key";

/// Builds a transport error whose original text held [`SECRET_URL`].
fn http_error() -> Error {
    let source = reqwest::Client::new()
        .get("http://u:p@host:99999/x?apikey=test-key")
        .build()
        .expect_err("an out-of-range port fails to build");
    crate::transport::http_error(source, Some(Method::POST))
}

/// Builds a decoder failure on a body that quotes [`SECRET_URL`].
fn deserialization(endpoint: Endpoint) -> Error {
    Error::Deserialization {
        endpoint,
        source: serde_json::from_str::<u32>(&format!("\"{SECRET_URL}\""))
            .expect_err("a string is not a u32")
            .into(),
    }
}

/// Builds what Bazarr answered with `status`.
fn refusal(status: u16) -> ApiError {
    ApiError::from_body(Method::DELETE, status, b"from Bazarr", None)
}

/// One row per variant: the error, its Display, whether it has a source,
/// its public message, `is_not_found` and `outcome_unknown`.
#[expect(
    clippy::too_many_lines,
    reason = "one flat table row per variant reads better than splitting it"
)]
fn rows() -> Vec<(Error, &'static str, bool, &'static str, bool, bool)> {
    let key = SecretString::from(API_KEY);
    vec![
        (
            http_error(),
            "HTTP transport error",
            true,
            "Bazarr request failed: the request could not be built",
            false,
            false,
        ),
        (
            Error::Timeout {
                kind: TimeoutKind::Transfer,
                method: Method::POST,
            },
            "the transfer timeout elapsed before Bazarr answered",
            false,
            "the transfer timeout elapsed before Bazarr answered",
            false,
            true,
        ),
        (
            Error::Redirected {
                status: 302,
                location: Some(SECRET_URL.to_owned()),
            },
            "Bazarr answered with a redirect (302 to http://u:p@host/x?apikey=test-key); check base_url",
            false,
            "Bazarr answered with a redirect (302); check base_url",
            false,
            false,
        ),
        (
            Error::Authentication {
                response: refusal(401),
            },
            "Bazarr rejected the API key (401)",
            false,
            "Bazarr rejected the API key (401)",
            false,
            false,
        ),
        (
            Error::Forbidden {
                response: refusal(403),
            },
            "Bazarr refused access to this request (403)",
            false,
            "Bazarr refused access to this request (403)",
            false,
            false,
        ),
        (
            Error::BackupNotDeleted {
                filename: "nightly.zip".to_owned(),
                response: refusal(400),
            },
            "backup nightly.zip does not exist or Bazarr could not delete it",
            false,
            "Bazarr rejected the request (HTTP 400)",
            false,
            false,
        ),
        (
            Error::JobNotPending {
                id: JobId::new(5).unwrap(),
                response: refusal(400),
            },
            "job 5 is not pending or does not exist",
            false,
            "Bazarr rejected the request (HTTP 400)",
            false,
            false,
        ),
        (
            Error::Api(ApiError::from_body(
                Method::DELETE,
                404,
                format!("{SECRET_URL} missing {API_KEY}").as_bytes(),
                Some(&key),
            )),
            "API error (404): http://u:p@host/x?apikey=******** missing ********",
            false,
            "Bazarr rejected the request (HTTP 404)",
            true,
            false,
        ),
        (
            Error::RateLimited {
                retry_after: Duration::from_secs(30),
                response: refusal(429),
            },
            "Bazarr rate limited the request; retry after 30s",
            false,
            "Bazarr rate limited the request; retry after 30s",
            false,
            false,
        ),
        (
            Error::InvalidInput {
                field: "selector",
                message: Cow::Borrowed("specify at least one series id or episode id"),
            },
            "invalid selector: specify at least one series id or episode id",
            false,
            "invalid selector: specify at least one series id or episode id",
            false,
            false,
        ),
        (
            deserialization(Endpoint::new(Method::PATCH, &["api", "subtitles"])),
            "could not decode the Bazarr response from PATCH /api/subtitles",
            true,
            "could not decode the Bazarr response from PATCH /api/subtitles",
            false,
            true,
        ),
        (
            Error::Config(ConfigError::BlankApiKey {
                source: "BAZARR_API_KEY".to_owned(),
            }),
            "configuration error: the API key from BAZARR_API_KEY is blank",
            false,
            "configuration error: the API key from BAZARR_API_KEY is blank",
            false,
            false,
        ),
        (
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                SECRET_URL,
            )),
            "I/O error",
            true,
            "I/O error: permission denied",
            false,
            false,
        ),
        (
            Error::MissingApiKey,
            "no API key configured; set BAZARR_API_KEY, BAZARR_API_KEY_FILE, --api-key, or api_key in config.toml",
            false,
            "no API key configured; set BAZARR_API_KEY, BAZARR_API_KEY_FILE, --api-key, or api_key in config.toml",
            false,
            false,
        ),
    ]
}

/// Lists the variants once, for both the exhaustive match and the names the
/// rows must cover: a new variant does not compile until it is listed, and
/// then needs a row.
macro_rules! variants {
    ($($name:ident),+ $(,)?) => {
        const VARIANTS: &[&str] = &[$(stringify!($name)),+];

        /// Names the variant of `error`.
        fn variant(error: &Error) -> &'static str {
            match error {
                $(Error::$name { .. } => stringify!($name),)+
            }
        }
    };
}

variants! {
    Http,
    Timeout,
    Redirected,
    Authentication,
    Forbidden,
    BackupNotDeleted,
    JobNotPending,
    Api,
    RateLimited,
    InvalidInput,
    Deserialization,
    Config,
    Io,
    MissingApiKey,
}

#[test]
fn every_variant_has_one_row() {
    let rows = rows();
    let covered: Vec<_> = rows.iter().map(|row| variant(&row.0)).collect();
    assert_eq!(covered, VARIANTS);
}

#[test]
fn each_variant_displays_classifies_and_words_its_public_message() {
    for (error, display, has_source, public, not_found, unknown) in rows() {
        let name = variant(&error);
        assert_eq!(error.to_string(), display, "{name} Display");
        assert_eq!(error.source().is_some(), has_source, "{name} source");
        assert_eq!(error.public_message(), public, "{name} public message");
        assert_eq!(error.is_not_found(), not_found, "{name} is_not_found");
        assert_eq!(error.outcome_unknown(), unknown, "{name} outcome_unknown");
    }
}

#[test]
fn no_cause_repeats_in_its_parent_display() {
    for (error, ..) in rows() {
        let mut parent: &dyn std::error::Error = &error;
        while let Some(cause) = parent.source() {
            let text = cause.to_string();
            assert!(
                text.is_empty() || !parent.to_string().contains(&text),
                "{}: {text:?} repeats in {:?}",
                variant(&error),
                parent.to_string()
            );
            parent = cause;
        }
    }
}

#[test]
fn public_message_holds_neither_the_api_key_nor_the_host() {
    for (error, ..) in rows() {
        let message = error.public_message();
        assert!(!message.contains(API_KEY), "{message}");
        assert!(!message.contains("host"), "{message}");
    }
}

#[test]
fn transport_error_source_holds_no_url() {
    let error = http_error();
    let mut text = String::new();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    assert!(!text.contains("apikey"), "{text}");
    assert!(!text.contains(API_KEY), "{text}");
}

/// Lists the failures of a `method` request, each with whether a write that
/// failed this way may have taken effect.
fn failures(method: &Method) -> Vec<(Error, bool)> {
    let http = |cause| {
        let Error::Http(error) = http_error() else {
            panic!("expected a transport error")
        };
        Error::Http(HttpError {
            method: Some(method.clone()),
            cause,
            ..error
        })
    };
    let timeout = |kind| Error::Timeout {
        kind,
        method: method.clone(),
    };
    let api = |status| Error::Api(ApiError::from_body(method.clone(), status, b"", None));
    vec![
        (http(HttpCause::Refused), false),
        (http(HttpCause::Dns), false),
        (http(HttpCause::Tls), false),
        (http(HttpCause::Connect), false),
        (http(HttpCause::Body), true),
        (http(HttpCause::Other), true),
        (timeout(TimeoutKind::Connect), false),
        (timeout(TimeoutKind::Request), true),
        (timeout(TimeoutKind::Transfer), true),
        (api(400), false),
        (api(500), false),
        (api(502), true),
        (api(503), false),
        (api(504), true),
        (
            deserialization(Endpoint::new(method.clone(), &["api", "subtitles"])),
            true,
        ),
    ]
}

#[test]
fn only_a_write_that_may_have_reached_bazarr_has_an_unknown_outcome() {
    for (error, unknown) in failures(&Method::PATCH) {
        assert_eq!(error.outcome_unknown(), unknown, "PATCH: {error:?}");
    }
    for (error, _) in failures(&Method::GET) {
        assert!(!error.outcome_unknown(), "GET: {error:?}");
    }
}

#[test]
fn api_error_other_than_404_is_not_not_found() {
    assert!(!Error::Api(ApiError::from_body(Method::GET, 400, b"", None)).is_not_found());
}

#[test]
fn api_error_masks_the_api_key_and_keeps_the_other_text() {
    let rows = [
        (
            Some("k3y/+v"),
            "prek3y/+vpost k3y/+v",
            "pre********post ********",
        ),
        (
            Some("k3y/+v"),
            "GET http://h/x?q=k3y%2F%2Bv&n=1",
            "GET http://h/x?q=********&n=1",
        ),
        (Some("k-._~9"), "k-._~9", "********"),
        (
            Some("k3y"),
            "/tv/Secret/Season 01: password: swordfish",
            "/tv/Secret/Season 01: password: swordfish",
        ),
        (Some(""), "no key", "no key"),
        (None, "apikey=abc", "apikey=abc"),
    ];
    for (key, body, expected) in rows {
        let key = key.map(SecretString::from);
        let error = ApiError::from_body(Method::GET, 500, body.as_bytes(), key.as_ref());
        assert_eq!(error.message(), expected, "{body}");
    }
}

#[test]
fn api_error_reads_a_lone_text_out_of_json_and_keeps_any_other_body_whole() {
    let invalid = r#"{"errors": {"id": "not a valid int"}, "message": "Input payload failed"}"#;
    for (body, message) in [
        // Bazarr answers most refusals with a bare JSON string and a newline.
        (
            "\"Episode \\\"Pilot\\\" not found\"\n",
            "Episode \"Pilot\" not found",
        ),
        (r#"{"message": "a"}"#, "a"),
        (r#"{"detail": "b"}"#, "b"),
        (r#"{"error": {"message": "c"}}"#, "c"),
        (invalid, invalid),
        (r#"{"message": ""}"#, r#"{"message": ""}"#),
        (r#"{"reason": "d"}"#, r#"{"reason": "d"}"#),
        ("  two\n\tlines\n", "  two\n\tlines\n"),
    ] {
        let error = ApiError::from_body(Method::GET, 400, body.as_bytes(), None);
        assert_eq!(error.message(), message);
    }
}

#[test]
fn api_error_drops_a_key_the_cap_cuts_in_two() {
    let key = SecretString::from("k3y/+vabcdef");
    for written in ["k3y/+vabcdef", "k3y%2F%2Bvabcdef"] {
        for kept in 1..written.len() {
            let text = "x".repeat(MAX_ERROR_BODY_BYTES - kept);
            let error = ApiError::from_body(
                Method::GET,
                500,
                format!("{text}{written}").as_bytes(),
                Some(&key),
            );
            assert_eq!(error.message(), format!("{text}…"), "{kept} of {written}");
        }
    }
}

#[test]
fn api_error_stays_capped_when_masking_lengthens_the_text() {
    let body = "k".repeat(8192);
    let error = ApiError::from_body(
        Method::GET,
        500,
        body.as_bytes(),
        Some(&SecretString::from("k")),
    );
    assert_eq!(error.message(), format!("{}…", "*".repeat(8192)));
}

#[test]
fn deserialization_error_drops_body_values() {
    let error = DeserializationError::from(
        serde_json::from_str::<Vec<u8>>(&format!("\"{SECRET_URL}\"")).unwrap_err(),
    );
    assert_eq!(
        error.to_string(),
        "invalid type: string, expected a sequence at line 1 column 35"
    );
    assert!(!format!("{error:?}").contains("host"));
}

#[test]
fn deserialization_error_masks_unknown_variant_names() {
    #[derive(Debug, serde::Deserialize)]
    enum Kind {
        Alpha,
    }
    let error =
        DeserializationError::from(serde_json::from_str::<Kind>("\"hunter2\"").unwrap_err());
    assert_eq!(
        error.to_string(),
        "unknown variant ********, expected `Alpha` at line 1 column 9"
    );
    assert!(matches!(Kind::Alpha, Kind::Alpha));
}

#[test]
fn deserialization_error_keeps_syntax_text() {
    let error = DeserializationError::from(serde_json::from_str::<Vec<u8>>("[1 x]").unwrap_err());
    assert_eq!(error.to_string(), "expected `,` or `]` at line 1 column 4");
}

#[test]
fn file_config_error_names_the_file_and_the_failure_kind() {
    let error = ConfigError::File {
        path: "/etc/bazarr.toml".into(),
        kind: std::io::ErrorKind::PermissionDenied,
    };
    assert_eq!(
        error.to_string(),
        "could not read the config file /etc/bazarr.toml: permission denied"
    );
}

#[test]
fn toml_config_error_names_the_file_line_and_column() {
    let error = ConfigError::Toml {
        path: "config.toml".into(),
        line: Some(2),
        column: Some(11),
        message: "expected a boolean".into(),
    };
    assert_eq!(
        error.to_string(),
        "invalid config file config.toml at line 2, column 11: expected a boolean"
    );
}

#[test]
fn invalid_env_config_error_names_the_variable_and_the_accepted_values() {
    let error = ConfigError::InvalidEnv {
        var: "BAZARR_HTTP_TIMEOUT_SECS",
        expected: "a whole number of seconds",
    };
    assert_eq!(
        error.to_string(),
        "invalid BAZARR_HTTP_TIMEOUT_SECS: expected a whole number of seconds"
    );
}

#[test]
fn secret_file_config_error_names_the_file_and_the_failure_kind() {
    let error = ConfigError::SecretFile {
        source: "BAZARR_API_KEY_FILE",
        path: "/run/secrets/key".into(),
        kind: std::io::ErrorKind::NotFound,
    };
    assert_eq!(
        error.to_string(),
        "could not read the API key file /run/secrets/key named by BAZARR_API_KEY_FILE: entity not found"
    );
}
