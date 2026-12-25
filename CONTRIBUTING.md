# Contributing

Bug reports, fixes and new operations are welcome. For anything larger than a
small fix, open an issue first so the approach can be agreed before you write
it.

## Setup

The toolchain is pinned in `rust-toolchain.toml`; `rustup` installs it on the
first build. The checks also need:

- [`just`](https://github.com/casey/just) to run the recipes in `justfile`;
- [`cargo-nextest`](https://nexte.st), [`cargo-hack`](https://github.com/taiki-e/cargo-hack),
  [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and
  [`cargo-shear`](https://github.com/Boshen/cargo-shear);
- [`typos`](https://github.com/crate-ci/typos), [`tombi`](https://tombi-toml.github.io/tombi/)
  and [`ast-grep`](https://ast-grep.github.io);
- optionally [`prek`](https://github.com/j178/prek) (`prek install`) to run the
  fast checks from `.pre-commit-config.yaml` on every commit.

Run `just` to list the recipes.

## Before you open a pull request

Run `just verify` and make it pass. It runs the same checks as CI: hygiene checks
(typos, TOML format and lint, ast-grep rules), `cargo fmt --check`, Clippy with
warnings denied, every test and doctest, rustdoc with warnings denied,
`cargo deny` and `cargo shear`. Clippy also checks each crate alone with each of
its features. `just fmt` formats the Rust code and `tombi format` the TOML.

No Bazarr server is needed. Most tests answer requests from an in-memory
transport with JSON as Bazarr 1.6.2 sends it, in
`crates/bazarr-core/tests/fixtures/`, and a few use a local mock server
(`wiremock`). CLI output, the list of MCP tools and decoded models are covered by
`insta` snapshots: review changed snapshots with `cargo insta review` and commit
them with the change.

## Adding an operation

Each operation is declared once in `bazarr-catalog` and served by both the CLI
and the MCP server:

1. Add the model and a typed method on the matching resource handle in
   `bazarr-core`, with a fixture of the JSON Bazarr sends.
2. In `crates/bazarr-catalog/src/ops/`, declare the operation with the
   `operation!` macro (tool name, title, help, safety policy, CLI path, tool
   description) and implement `Run` for it. A destructive operation also states
   its `consequence`, which the MCP server shows when it asks for confirmation.
   When some parameters do not fit together, implement `Run::check` to refuse
   them before that question. Register the operation in
   `crates/bazarr-catalog/src/visit.rs`.
3. In `crates/bazarr-cli/src/views/`, add how its output renders.

Tests walk the catalogue and fail until the new operation has its request,
receipt, rendering and tool tests. The crate READMEs under `crates/` describe
each layer.

## Commits and releases

Write commit messages and pull request titles as
[Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`,
`docs:`, `chore:`): releases are cut by release-plz, which builds the
changelog from them. Maintainers merge the standing release PR; you don't need
to bump versions.

## Security

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md),
not in an issue.
