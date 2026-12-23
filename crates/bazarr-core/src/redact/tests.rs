use serde_json::{Value, json};

use super::{MASKED_VALUE, Redacted, redact_text};
use crate::{BazarrClient, Config, SecretString};

fn redacted(value: &Value) -> Value {
    Redacted::new(value).unwrap().into_value()
}

#[test]
fn masks_each_sensitive_key_form_in_json() {
    let rows = [
        (json!({ "api_key": "v" }), json!({ "api_key": "********" })),
        (json!({ "apiKey": "v" }), json!({ "apiKey": "********" })),
        (json!({ "api-key": "v" }), json!({ "api-key": "********" })),
        (
            json!({ "api%5Fkey": "v" }),
            json!({ "api%5Fkey": "********" }),
        ),
        (
            json!({ "API%2dKEY": "v" }),
            json!({ "API%2dKEY": "********" }),
        ),
        (
            json!({ "apitoken": "v" }),
            json!({ "apitoken": "********" }),
        ),
        (json!({ "Token": "v" }), json!({ "Token": "********" })),
        (
            json!({ "access_token": "v" }),
            json!({ "access_token": "********" }),
        ),
        (
            json!({ "refreshToken": "v" }),
            json!({ "refreshToken": "********" }),
        ),
        (
            json!({ "password": "v" }),
            json!({ "password": "********" }),
        ),
        (json!({ "passwd": "v" }), json!({ "passwd": "********" })),
        (json!({ "passkey": "v" }), json!({ "passkey": "********" })),
        (json!({ "secret": "v" }), json!({ "secret": "********" })),
        (
            json!({ "client_secret": "v" }),
            json!({ "client_secret": "********" }),
        ),
        (
            json!({ "Authorization": "v" }),
            json!({ "Authorization": "********" }),
        ),
        (json!({ "cookie": "v" }), json!({ "cookie": "********" })),
        (
            json!({ "Set-Cookie": "v" }),
            json!({ "Set-Cookie": "********" }),
        ),
        (
            json!({ "X-Api-Key": "v" }),
            json!({ "X-Api-Key": "********" }),
        ),
        (
            json!({ "tokens": "v", "mytoken": "v", "key": "v" }),
            json!({ "tokens": "v", "mytoken": "v", "key": "v" }),
        ),
    ];
    for (input, expected) in rows {
        assert_eq!(redacted(&input), expected, "{input}");
    }
}

#[test]
fn keeps_the_json_type_of_a_masked_value() {
    let rows = [
        (json!({ "token": "v" }), json!({ "token": "********" })),
        (json!({ "token": 42 }), json!({ "token": "********" })),
        (json!({ "token": true }), json!({ "token": "********" })),
        (json!({ "token": null }), json!({ "token": null })),
        (
            json!({ "token": ["a", 1, null] }),
            json!({ "token": ["********", "********", null] }),
        ),
        (
            json!({ "token": { "a": "x", "b": { "c": false } } }),
            json!({ "token": { "a": "********", "b": { "c": "********" } } }),
        ),
    ];
    for (input, expected) in rows {
        assert_eq!(redacted(&input), expected, "{input}");
    }
}

#[test]
fn masks_each_free_text_rule() {
    let rows = [
        (
            "http://user:pass@host:6767/x",
            "http://********@host:6767/x",
        ),
        ("see ftp://user@host now", "see ftp://********@host now"),
        ("mail a@b.example", "mail a@b.example"),
        (
            "GET http://h/api?page=1&apikey=v#token=w",
            "GET http://h/api?page=1&apikey=********#token=********",
        ),
        (
            "http://h/api?api%5Fkey=v&x=1",
            "http://h/api?api%5Fkey=********&x=1",
        ),
        (
            "http://h/api/apikey/v/series",
            "http://h/api/apikey/********/series",
        ),
        (
            "Authorization: Bearer abc.def",
            "Authorization: Bearer ********",
        ),
        (
            "authorization: basic dXNlcjpw rest",
            "authorization: basic ******** rest",
        ),
        (
            "Cookie: session=abc; theme=dark\nnext",
            "Cookie: ********\nnext",
        ),
        ("X-Api-Key: abc", "X-Api-Key: ********"),
        ("password=hunter2 next", "password=******** next"),
        ("secret: s3, user: u", "secret: ********, user: u"),
        (
            r#"{"token":"a b","user":"u"}"#,
            r#"{"token":"********","user":"u"}"#,
        ),
        (r#"{"token": "a\"b"}"#, r#"{"token": "********"}"#),
        ("{'passwd': 'x y'}", "{'passwd': '********'}"),
        (
            r#"tokens=1 mytoken=2 token= {"secret": ""}"#,
            r#"tokens=1 mytoken=2 token= {"secret": ""}"#,
        ),
    ];
    for (input, expected) in rows {
        assert_eq!(redact_text(input), expected, "{input}");
    }
}

#[test]
fn applies_the_free_text_rules_to_json_string_leaves() {
    assert_eq!(
        redacted(&json!({ "message": "GET http://h/api?apikey=v" })),
        json!({ "message": "GET http://h/api?apikey=********" })
    );
}

#[test]
fn leaves_text_without_secrets_borrowed() {
    assert!(matches!(
        redact_text("nothing to see here"),
        std::borrow::Cow::Borrowed(_)
    ));
}

#[test]
fn the_client_masks_its_api_key_anywhere_in_a_string() {
    let client = BazarrClient::from_config(&Config {
        api_key: Some(SecretString::from("k3y/+v")),
        ..Config::default()
    })
    .unwrap();
    let value = json!({
        "message": "prek3y/+vpost",
        "url": "http://h/x?q=k3y%2F%2Bv&n=1",
        "nested": ["a k3y/+v b"],
    });
    assert_eq!(
        client.redact(&value).unwrap().into_value(),
        json!({
            "message": "pre********post",
            "url": "http://h/x?q=********&n=1",
            "nested": ["a ******** b"],
        })
    );
}

/// A scan that revisits earlier bytes would take hours on this input, so a
/// quadratic regression hangs this test until the runner's timeout ends it.
#[test]
fn redaction_is_linear_in_the_length_of_the_text() {
    let text = "a=".repeat(512 * 1024);
    assert_eq!(redact_text(&text), text);
}

#[test]
fn redacted_serialises_the_masked_value_and_hides_it_from_debug() {
    let value = Redacted::new(&json!({ "password": "p" })).unwrap();
    assert_eq!(
        serde_json::to_string(&value).unwrap(),
        format!(r#"{{"password":"{MASKED_VALUE}"}}"#)
    );
    assert_eq!(format!("{value:?}"), "Redacted { .. }");
    assert_eq!(value.erase().as_value(), &json!({ "password": "********" }));
}

#[test]
fn masks_assignments_at_the_start_and_after_non_name_bytes() {
    for prefix in ["", "?", "&", " ", "(", "é", "日志："] {
        assert_eq!(
            redact_text(&format!("{prefix}apikey=秘密🔑) remaining text")),
            format!("{prefix}apikey=********) remaining text"),
            "{prefix:?}"
        );
    }
}

#[test]
fn keeps_each_value_terminator_and_the_text_after_it() {
    for terminator in [
        "&", "#", " ", "\t", "\n", "\r", "\u{000b}", "\u{000c}", "\"", "'", "<", ">", ")", "]",
    ] {
        assert_eq!(
            redact_text(&format!(
                "GET http://h/api?apikey=SECRET{terminator}tail=public"
            )),
            format!("GET http://h/api?apikey=********{terminator}tail=public"),
            "{terminator:?}"
        );
    }
}

#[test]
fn masks_every_secret_in_a_line_and_leaves_longer_names_alone() {
    let rows = [
        (
            "apikey=abc&token=def password=ghi#passkey=jkl] end",
            "apikey=********&token=******** password=********#passkey=********] end",
        ),
        (
            "Failed? GET http://h:8989/api/v3/series?apikey=K then http://h/x?API_KEY=K",
            "Failed? GET http://h:8989/api/v3/series?apikey=******** then http://h/x?API_KEY=********",
        ),
        (
            "api%6bey=abc access_token=abc secret=abc {'apikey': 'abc'}",
            "api%6bey=******** access_token=******** secret=******** {'apikey': '********'}",
        ),
        (
            "notapikey=keep my_apikey=keep 1apikey=keep https://x/y?notapikey=keep",
            "notapikey=keep my_apikey=keep 1apikey=keep https://x/y?notapikey=keep",
        ),
        ("apikey=******** apikey=", "apikey=******** apikey="),
    ];
    for (input, expected) in rows {
        assert_eq!(redact_text(input), expected, "{input}");
    }
}
