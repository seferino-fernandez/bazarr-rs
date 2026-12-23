//! The CLI's side of every operation: its confirmation description and how
//! its output renders, keyed by operation type.

mod blacklist;
mod episode;
mod history;
mod languages;
mod library;
mod macros;
mod movie;
mod profiles;
mod provider;
mod series;
mod subtitles;
mod system;
mod view;
mod wanted;

pub(crate) use macros::receipt_views;
#[cfg(test)]
pub(crate) use view::wrap_for;
pub(crate) use view::{Invocation, View, invocation};
