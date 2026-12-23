//! Tool body tests: each calls a tool through `tools/call` against a mock
//! Bazarr transport and asserts the typed core request and the result the client receives.
//!
//! Every group module lists its tests in a `COVERAGE` table of
//! `(tool name, test fn)`. The test fn reference makes each entry name a test
//! that exists, and the `coverage` checks hold the tables against the router
//! in both directions.

mod actions;
mod blacklist;
mod coverage;
mod history;
mod languages;
mod library;
mod list_outputs;
mod messages;
mod paging;
mod providers;
mod subtitle_edit;
mod subtitle_info;
mod subtitles;
mod system;
mod uploads;

use coverage::Coverage;
use messages::{EPISODE_NEEDS_SERIES_ID, MOVIE_TAKES_NO_SERIES_ID};
use paging::FIRST_PAGE;
