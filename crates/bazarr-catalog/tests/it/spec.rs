//! Checks that every called GET route has a fixture and every fixture route is
//! called by an operation.

use std::collections::BTreeSet;

use bazarr_core::testing::fixtures;

use crate::requests::request_table;

/// Collects every `(method, route)` a request-table row sends.
fn called_routes() -> BTreeSet<(String, String)> {
    request_table()
        .into_iter()
        .map(|(_, _, actual, _)| (actual.method.to_string(), actual.route))
        .collect()
}

#[test]
fn every_called_json_read_has_a_fixture_and_every_fixture_a_called_route() {
    let answered: BTreeSet<(String, String)> = fixtures::ALL
        .iter()
        .flat_map(|fixture| {
            fixture
                .routes
                .iter()
                .map(|route| (fixture.method.to_string(), (*route).to_owned()))
        })
        .collect();
    let called = called_routes();

    let bare_reads: Vec<_> = called
        .iter()
        .filter(|(method, _)| method == "GET")
        .filter(|route| !answered.contains(*route))
        .collect();
    assert!(
        bare_reads.is_empty(),
        "GET routes with no fixture: {bare_reads:?}"
    );

    let orphans: Vec<_> = answered.difference(&called).collect();
    assert!(
        orphans.is_empty(),
        "fixture routes no operation calls: {orphans:?}"
    );
}
