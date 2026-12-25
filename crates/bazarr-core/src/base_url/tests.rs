use super::BaseUrl;
use crate::{Error, error::ConfigError};
use std::assert_matches;

/// Returns the reason `input` is rejected, failing if it parses.
fn rejection(input: &str) -> &'static str {
    match BaseUrl::parse(input) {
        Err(ConfigError::InvalidBaseUrl { reason }) => reason,
        other => panic!("expected {input:?} to be rejected, got {other:?}"),
    }
}

#[test]
fn rejects_a_scheme_other_than_http_or_https() {
    assert_eq!(rejection("ftp://h"), "must be an http or https URL");
}

#[test]
fn rejects_userinfo() {
    assert_eq!(
        rejection("http://u:p@h"),
        "must not contain a username or password"
    );
    assert_eq!(
        rejection("http://u@h"),
        "must not contain a username or password"
    );
}

#[test]
fn rejects_a_query() {
    assert_eq!(rejection("http://h/?q=1"), "must not contain a query");
}

#[test]
fn rejects_a_fragment() {
    assert_eq!(rejection("http://h/#f"), "must not contain a fragment");
}

#[test]
fn rejects_text_that_is_not_a_url() {
    assert_eq!(rejection("not a url"), "is not a valid URL");
}

#[test]
fn rejects_a_url_that_cannot_be_a_base() {
    assert_eq!(rejection("mailto:x"), "must be an http or https URL");
}

#[test]
fn rejection_never_echoes_the_input() {
    let error = Error::Config(BaseUrl::parse("http://user:hunter2@h").unwrap_err());
    assert!(!error.to_string().contains("hunter2"), "{error}");
    assert!(!format!("{error:?}").contains("hunter2"), "{error:?}");
}

#[test]
fn trims_trailing_slashes_and_keeps_the_path_prefix() {
    assert_eq!(
        BaseUrl::parse("http://h/bazarr//").unwrap().as_str(),
        "http://h/bazarr"
    );
    assert_eq!(
        BaseUrl::parse("http://h:6767/").unwrap().as_str(),
        "http://h:6767/"
    );
}

#[test]
fn endpoint_segments_are_appended_after_the_path_prefix() {
    let base = BaseUrl::parse("http://h/bazarr/").unwrap();
    assert_eq!(
        base.endpoint(&["api", "series"]).unwrap().as_str(),
        "http://h/bazarr/api/series"
    );
    let root = BaseUrl::parse("https://h:8443").unwrap();
    assert_eq!(
        root.endpoint(&["api", "series"]).unwrap().as_str(),
        "https://h:8443/api/series"
    );
}

#[test]
fn a_segment_with_a_slash_or_space_is_percent_encoded() {
    let base = BaseUrl::parse("http://h").unwrap();
    assert_eq!(
        base.endpoint(&["api", "a/b c"]).unwrap().as_str(),
        "http://h/api/a%2Fb%20c"
    );
}

#[test]
fn a_segment_that_would_change_the_path_is_rejected() {
    let base = BaseUrl::parse("http://h/bazarr").unwrap();
    // The URL parser drops tabs and line breaks, which would leave `..`.
    for segment in [".", "..", ".\t.", ".\n.", "\r..", "se\tries"] {
        let error = base.endpoint(&["api", segment]).unwrap_err();
        assert_matches!(
            error,
            Error::InvalidInput { field: "path", .. },
            "{segment:?}"
        );
    }
}

#[test]
fn an_encoded_dot_dot_segment_stays_literal() {
    let base = BaseUrl::parse("http://h/bazarr").unwrap();
    assert_eq!(
        base.endpoint(&["api", "%2e%2e"]).unwrap().as_str(),
        "http://h/bazarr/api/%252e%252e"
    );
}

#[test]
fn localhost_is_loopback() {
    assert!(
        BaseUrl::parse("http://localhost:6767")
            .unwrap()
            .is_loopback()
    );
}

#[test]
fn any_address_in_127_slash_8_is_loopback() {
    assert!(
        BaseUrl::parse("http://127.0.0.1:6767")
            .unwrap()
            .is_loopback()
    );
    assert!(BaseUrl::parse("http://127.1.2.3").unwrap().is_loopback());
}

#[test]
fn ipv6_loopback_address_is_loopback() {
    assert!(BaseUrl::parse("http://[::1]:6767").unwrap().is_loopback());
}

#[test]
fn lan_hosts_are_not_loopback() {
    assert!(
        !BaseUrl::parse("http://bazarr.lan:6767")
            .unwrap()
            .is_loopback()
    );
    assert!(
        !BaseUrl::parse("http://10.0.0.5:6767")
            .unwrap()
            .is_loopback()
    );
}

#[test]
fn the_default_addresses_bazarr_on_its_default_local_port() {
    assert_eq!(BaseUrl::default().as_str(), "http://localhost:6767/");
}
