//! Every operation type, grouped by the part of Bazarr it acts on.

// Adding an operation:
// 1. Declare its type with `operation!` in the family module under `src/ops/`,
//    naming each CLI path's arguments type, implement `Run` for it next to its
//    parameter struct, implement `CliArgs` for each arguments type, implement
//    `McpOperation` (or list it in `plain!` in `src/mcp.rs` when the tool takes
//    the parameters and returns the output as they are), and add it to `visit`.
// 2. Add its request rows to `tests/it/requests.rs`, its policy row to
//    `tests/it/policy.rs`, and, for a write, its receipt row to
//    `tests/it/receipts.rs`.
// 3. In `bazarr-cli`, implement its `View` and list it in `views!`
//    (`src/views/view.rs`); if it opens a new command group, add the group to
//    `GROUPS` (`src/catalogue.rs`).

pub mod blacklist;
pub mod history;
mod kind;
pub mod library;
mod macros;
pub mod providers;
pub mod subtitles;
pub mod system;
