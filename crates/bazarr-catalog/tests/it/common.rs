//! Helpers shared by the catalogue's table tests.

use std::collections::BTreeSet;

use bazarr_catalog::{Operation, Spec, Visitor, visit};

/// Collects every operation's spec, in `visit` order.
pub(crate) fn specs() -> Vec<Spec> {
    struct Specs(Vec<Spec>);
    impl Visitor for Specs {
        fn operation<O: Operation>(&mut self) {
            self.0.push(O::SPEC);
        }
    }
    let mut specs = Specs(Vec::new());
    visit(&mut specs);
    specs.0
}

/// Returns every operation's tool name.
pub(crate) fn names() -> BTreeSet<&'static str> {
    specs().into_iter().map(|spec| spec.name).collect()
}
