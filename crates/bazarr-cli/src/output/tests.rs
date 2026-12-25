use std::io;

use super::csv::write_csv_field;
use super::table::{build_table, write_table};
use super::*;
use bazarr_core::models::Paging;

fn escape_csv_field(field: &str) -> String {
    written(|out| write_csv_field(out, field))
}

#[test]
fn escape_csv_plain() {
    assert_eq!(escape_csv_field("hello"), "hello");
}

#[test]
fn escape_csv_with_comma() {
    assert_eq!(escape_csv_field("hello,world"), "\"hello,world\"");
}

#[test]
fn escape_csv_with_quotes() {
    assert_eq!(escape_csv_field(r#"say "hi""#), r#""say ""hi""""#);
}

#[test]
fn escape_csv_with_newline() {
    assert_eq!(escape_csv_field("line1\nline2"), "\"line1\nline2\"");
}

#[test]
fn escape_csv_with_carriage_return() {
    assert_eq!(escape_csv_field("a\rb"), "\"a\rb\"");
}

#[test]
fn escape_csv_with_comma_and_quotes() {
    assert_eq!(escape_csv_field(r#"a,"b""#), r#""a,""b""""#);
}

#[test]
fn bool_label_spelling() {
    assert_eq!(bool_label(Some(true)), "Yes");
    assert_eq!(bool_label(Some(false)), "No");
    assert_eq!(bool_label(None), "");
}

#[test]
fn cell_leaves_an_absent_value_empty() {
    assert_eq!(cell(Some(&3)), "3");
    assert_eq!(cell(Some(&"x")), "x");
    assert_eq!(cell::<u32>(None), "");
}

#[test]
fn truncates_wide_cell_at_forced_width() {
    let headers = ["Name", "Path"];
    let rows = vec![vec![
        "Show".to_string(),
        "/very/long/library/path/that/will/not/fit/in/a/narrow/terminal/at/all".to_string(),
    ]];
    let rendered = build_table(&headers, rows, Some(40)).to_string();

    assert!(
        rendered.contains('…'),
        "expected an ellipsis in the truncated output, got:\n{rendered}"
    );
    for line in rendered.lines() {
        assert!(
            line.chars().count() <= 40,
            "line exceeds forced width 40: {line:?}"
        );
    }
}

#[test]
fn a_terminal_of_no_width_gets_the_full_table() {
    let headers = ["Name", "Status"];
    let render = |width| build_table(&headers, sample_rows(), width).to_string();
    assert_eq!(render(TableWidth::Fixed(0)), render(TableWidth::Full));
}

#[test]
fn no_truncation_when_content_fits() {
    let headers = ["Name", "Status"];
    let rows = vec![vec!["Show".to_string(), "Active".to_string()]];
    let rendered = build_table(&headers, rows, Some(120)).to_string();

    assert!(!rendered.contains('…'), "unexpected ellipsis:\n{rendered}");
    assert!(rendered.contains("Show"));
    assert!(rendered.contains("Active"));
}

#[test]
fn truncation_indicator_is_single_char_ellipsis() {
    let headers = ["Path"];
    let rows = vec![vec![
        "/a/path/long/enough/to/require/truncation/in/a/narrow/column".to_string(),
    ]];
    let rendered = build_table(&headers, rows, Some(20)).to_string();

    assert!(rendered.contains('…'), "expected '…':\n{rendered}");
    assert!(
        !rendered.contains("..."),
        "indicator must be '…', not '...':\n{rendered}"
    );
}

/// Runs a writer-backed helper into a buffer and returns what it wrote.
fn written(write: impl FnOnce(&mut Vec<u8>) -> io::Result<()>) -> String {
    let mut out = Vec::new();
    write(&mut out).unwrap();
    String::from_utf8(out).unwrap()
}

fn sample_rows() -> Vec<Vec<String>> {
    vec![
        vec!["Show".to_string(), "Active".to_string()],
        vec!["A, \"B\"".to_string(), String::new()],
    ]
}

#[test]
fn write_json_is_pretty_with_trailing_newline() {
    let mut out = Vec::new();
    write_json(&mut out, &serde_json::json!({"a": [1], "b": null})).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\n  \"a\": [\n    1\n  ],\n  \"b\": null\n}\n"
    );
}

#[test]
fn write_csv_escapes_and_ends_each_line() {
    let out = written(|out| write_csv(out, &["Name", "Status"], &sample_rows()));
    assert_eq!(out, "Name,Status\nShow,Active\n\"A, \"\"B\"\"\",\n");
}

#[test]
fn write_csv_empty_is_header_row_only() {
    let out = written(|out| write_csv(out, &["Name", "Status"], &[]));
    assert_eq!(out, "Name,Status\n");
}

#[test]
fn write_table_exact() {
    let out = written(|out| write_table(out, &["Name", "Status"], sample_rows(), Some(120)));
    assert_eq!(
        out,
        concat!(
            "+--------+--------+\n",
            "| Name   | Status |\n",
            "+=================+\n",
            "| Show   | Active |\n",
            "|--------+--------|\n",
            "| A, \"B\" |        |\n",
            "+--------+--------+\n",
        )
    );
}

#[test]
fn write_table_or_empty_writes_message_for_no_rows() {
    let out = written(|out| {
        write_table_or_empty(out, &["Name", "Status"], vec![], "No things.", Some(120))
    });
    assert_eq!(out, "No things.\n");
}

#[test]
fn write_table_or_empty_writes_table_for_rows() {
    let rows = sample_rows();
    let table = written(|out| write_table(out, &["Name", "Status"], rows.clone(), Some(120)));
    let out = written(|out| {
        write_table_or_empty(out, &["Name", "Status"], rows, "No things.", Some(120))
    });
    assert_eq!(out, table);
}

#[test]
fn paging_footer_names_the_page_the_page_count_and_the_records() {
    assert_eq!(
        paging_footer(Paging::window(0, 50), 137),
        "Page 1 of 3 (137 records)"
    );
    assert_eq!(
        paging_footer(Paging::window(100, 50), 137),
        "Page 3 of 3 (137 records)"
    );
    assert_eq!(
        paging_footer(Paging::window(10, 10), 0),
        "Page 2 of 1 (0 records)"
    );
    assert_eq!(
        paging_footer(Paging::default(), 7),
        "Page 1 of 1 (7 records)"
    );
}
