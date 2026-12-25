# bazarr-rs

[![crates.io](https://img.shields.io/crates/v/bazarr-cli.svg)](https://crates.io/crates/bazarr-cli)
[![docs.rs](https://img.shields.io/docsrs/bazarr-core)](https://docs.rs/bazarr-core)
[![CI](https://github.com/seferino-fernandez/bazarr-rs/actions/workflows/pr-check.yml/badge.svg?branch=main)](https://github.com/seferino-fernandez/bazarr-rs/actions/workflows/pr-check.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A command-line tool and MCP server for people who run
[Bazarr](https://www.bazarr.media), which manages subtitles for the TV shows
and movies tracked by Sonarr and Radarr. Find what is missing subtitles, search
providers, and download, upload or sync subtitles from the terminal, with
table, JSON or CSV output you can pipe into scripts. Or let an LLM client such
as Claude do it through an MCP server that can be locked to read-only and asks
for confirmation before destructive tools when the client supports it. Both
ship as prebuilt binaries for macOS, Linux and Windows. Underneath is
`bazarr-core`, a typed async Rust client you can use on its own.

![bazarr listing movies that are missing subtitles, uploading one, then piping JSON into jq](assets/demo.gif)

**Scope.** Speaks the HTTP API of Bazarr 1.6; the test fixtures were recorded
from 1.6.2. The MCP server speaks stdio only. The CLI and MCP server cover the
operations [listed below](#crates), not every endpoint; the library's raw
request reaches the rest. Bazarr's settings, including languages and provider
accounts, are still changed in its web UI.

bazarr-rs is an unofficial project, not affiliated with or endorsed by the
Bazarr team.

## Installation

Install prebuilt binaries with Homebrew (macOS and Linux):

```shell
brew install seferino-fernandez/tools/bazarr
brew install seferino-fernandez/tools/bazarr-mcp
```

Or with [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```shell
cargo binstall bazarr-cli
cargo binstall bazarr-mcp
```

Or build from [crates.io](https://crates.io/):

```shell
cargo install bazarr-cli
cargo install bazarr-mcp
```

The `bazarr-cli` crate installs the `bazarr` binary. Archives for each platform
are on the [releases page](https://github.com/seferino-fernandez/bazarr-rs/releases).
To use the library, add `bazarr-core = "0.1"` to `[dependencies]`. From a
checkout, `just install` builds and installs both binaries.

## Quick start

Point the CLI at your Bazarr and check that it answers:

```shell
export BAZARR_BASE_URL=http://localhost:6767
export BAZARR_API_KEY=your-api-key   # Bazarr: Settings > General > Security

bazarr status
bazarr system health
bazarr episodes wanted list --page-size 10
bazarr --output json movies wanted list
```

To give Claude Code access to the same server, save the API key to a file and
register `bazarr-mcp` with both variables set, read-only to start with:

```shell
claude mcp add bazarr \
  -e BAZARR_BASE_URL=http://localhost:6767 \
  -e BAZARR_API_KEY_FILE=/path/to/bazarr-api-key \
  -e BAZARR_MCP_READ_ONLY=true \
  -- bazarr-mcp
```

Without an API key the server exits at startup. Drop `BAZARR_MCP_READ_ONLY` to
allow writes. [MCP server](#mcp-server) covers other clients.

From a checkout, build with `just build`, test with `just test`, and run the CLI
with `cargo run -p bazarr-cli -- status`.

On a system with no CA certificates, such as a minimal container, requests to an
`https://` server or through a proxy fail with `Bazarr request failed: the
request could not be built`. Set `SSL_CERT_FILE` to the path of a CA bundle to
fix it.

## Crates

| Crate | Description |
| --- | --- |
| [`bazarr-core`](crates/bazarr-core) | Async Bazarr API client library |
| [`bazarr-catalog`](crates/bazarr-catalog) | Operation catalogue shared by the CLI and the MCP server |
| [`bazarr-cli`](crates/bazarr-cli) | Terminal CLI (`bazarr`) |
| [`bazarr-mcp`](crates/bazarr-mcp) | MCP server (`bazarr-mcp`) over stdio |

The CLI and the MCP server both depend on the core library, so requests,
authentication, configuration and errors live in one place. Both also read the
operation catalogue, which declares every operation once with its names, its
safety policy and the receipt a write returns:

```text
                 bazarr-core
     (BazarrClient, models, config, errors)
                      |
                bazarr-catalog
      (operations, policy presets, receipts)
                  /       \
         bazarr-cli       bazarr-mcp
         (clap CLI)       (rmcp server)
```

The crates cover these Bazarr domains:

- System status, health, releases, tasks, logs, background jobs, backups,
  announcements, the external webhook test, and filesystem browsers that show
  directories as Bazarr, Sonarr or Radarr sees them, for path-mapping diagnosis.
- Series, episodes, movies, wanted subtitles, and language profiles, plus
  title search across series and movies.
- Provider search, subtitle download, upload, deletion, synchronization,
  translation, modification, embedded-subtitle extraction, and media-track
  inspection.
- Subtitle history, statistics, blacklist management, and provider throttling.

## API client

[`bazarr-core`](crates/bazarr-core/README.md) is an async client built on
`reqwest` and Tokio. Load a [`Config`](#configuration) and build a
`BazarrClient` from it, or set it up with `BazarrClient::builder()`:

```rust
use bazarr_core::models::Paging;
use bazarr_core::{BazarrClient, Config, ConfigOverrides, Method};

async fn run() -> bazarr_core::Result<()> {
    let config = Config::load(ConfigOverrides::default())?;
    let client = BazarrClient::from_config(&config)?;

    let status = client.system().status().await?;
    if let Some(version) = &status.bazarr_version {
        println!("Bazarr {version}");
    }

    let paging = Paging::window(0, 25);
    let wanted = client.wanted().episodes(paging, &[]).await?;
    for episode in &wanted.data {
        println!("{:?} is missing subtitles", episode.episode_title);
    }

    let badges: serde_json::Value = client
        .request(Method::GET, ["api", "badges"])
        .send()
        .await?;
    println!("{badges}");
    Ok(())
}
```

The API key is sent as the `X-API-KEY` header, and every request path is
prefixed with `/api` (for example `/api/system/status`). Endpoints are grouped
behind resource handles (`client.system()`, `client.subtitles()`,
`client.history()`, and so on), and `client.request(..)` reaches any other route
through the same transport. Each endpoint method describes its call as a
request value (method, path, query, body, and how to decode the response) and
sends it through one private path that owns authentication, status handling
and decoding. Redirects are never followed, so
the API key never reaches another origin.

Each record comes back as `AsSent<T>`: read its typed fields directly, or
serialize it to get the JSON Bazarr sent, unknown fields included.

The client is hand-written: an exact-request table and JSON fixtures cover
every endpoint, and a small wiremock suite covers the real transport.

Every call returns `bazarr_core::Result<T>`. `Error` is `#[non_exhaustive]`
and separates transport failures (`Http`, `Timeout`), authentication
(`Authentication`, `Forbidden`, `MissingApiKey`), other API responses (`Api`,
`BackupNotDeleted`, `JobNotPending`, `RateLimited`, `Redirected`), input rejected
before sending (`InvalidInput`), `Deserialization`, `Config` and `Io`.
`Error::is_not_found`, `Error::outcome_unknown` (a failed write may have taken
effect), `Error::public_message` (text safe to show a user or an agent) and
`Error::response` (what Bazarr answered, in its own words) answer the common
questions without matching on variants. Error text never contains the API key.

## CLI

The `bazarr` binary is organised by resource:

| Command | Description |
| --- | --- |
| `bazarr status` | Server status (shortcut for `system status`) |
| `bazarr search` | Title search (shortcut for `library search`) |
| `bazarr system` | Health, tasks, logs, jobs, backups, announcements, webhook test, filesystem browsers |
| `bazarr library` | Search series and movies by title |
| `bazarr series` | Series, series-level actions and language profiles |
| `bazarr episodes` | Episodes, wanted episodes, history, subtitles and blacklist |
| `bazarr movies` | Movies, wanted movies, history, profiles, subtitles and blacklist |
| `bazarr history` | Subtitle-event history statistics |
| `bazarr subtitles` | Synchronize, translate, modify, extract or inspect subtitles |
| `bazarr profiles` | Configured language profiles |
| `bazarr languages` | Configured languages and codes |
| `bazarr providers` | Provider throttle status and reset |

Global options are `-o`/`--output table|json|csv` (default `table`, also when
piped), `--config`, `--base-url`, `--api-key`, `-y`/`--yes` and `-v`/`-q`.
Every command accepts them, and its `--help` lists them under "Global options",
each naming the variable that also sets it, if there is one. The most-used
commands end their `--help` with examples. Data goes to stdout and logs and errors to stderr, so
JSON and CSV output is safe to pipe.

Destructive commands (deleting subtitles, blacklist changes, subtitle sync and
mods, running a system task, clearing logs, emptying or deleting jobs, deleting
a backup, clearing a language profile) ask `Proceed? [y/N]` when both stdin and
stderr are a terminal. Otherwise they refuse to run unless `--yes` is given. See
the [CLI crate README](crates/bazarr-cli/README.md) for every command.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | Success, including when stdout is closed early (broken pipe) |
| `1` | Runtime failure: configuration, transport, authentication or API error, or an interactive confirmation declined |
| `2` | Usage error: unknown command, missing or invalid argument, an output format the command cannot write, or a destructive command run non-interactively without `--yes` |
| `3` | A check reported failure: `system webhooks test` when Bazarr reports the webhook failed |
| `4` | Bazarr accepted the write but has not done it yet (`"queued": true` in its receipt); see `bazarr system jobs list` |

Errors print as one `bazarr: <message>` line on stderr, after any output on
stdout, followed by a `bazarr: hint: ...` line when there is a next step, such
as listing the resource for valid ids.

### Shell completions

Static completion scripts are generated for bash, elvish, fish, nushell,
PowerShell and zsh. Write one to your shell's completion directory:

```shell
bazarr completions zsh > ~/.zsh/completions/_bazarr
bazarr completions bash > ~/.local/share/bash-completion/completions/bazarr
bazarr completions fish > ~/.config/fish/completions/bazarr.fish
bazarr completions nushell > ~/.config/nushell/completions/bazarr.nu
```

Dynamic completions ask the installed binary at completion time, so they never
go stale after an upgrade. They cover every shell except nushell. Add one line
to your shell's startup file:

```shell
source <(COMPLETE=bash bazarr)     # ~/.bashrc
source <(COMPLETE=zsh bazarr)      # ~/.zshrc
COMPLETE=fish bazarr | source      # ~/.config/fish/config.fish
```

`bazarr-mcp` supports the same `completions <shell>` subcommand and
`COMPLETE=<shell> bazarr-mcp`. From a checkout, `just completions <shell>` and
`just completions-mcp <shell>` print the scripts.

### Man pages

`bazarr man <dir>` writes a man page for the CLI and every subcommand into
`<dir>`, creating it if missing:

```shell
bazarr man ~/.local/share/man/man1
bazarr-mcp man ~/.local/share/man/man1
```

From a checkout, `just man <dir>` and `just man-mcp <dir>` do the same.

## MCP server

`bazarr-mcp` implements MCP **2026-07-28** with
[`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) 3.x and negotiates
down to every earlier protocol version rmcp supports. It runs over stdio,
launched by the MCP client as a subprocess. For Claude Desktop
(`claude_desktop_config.json`) or a project's `.mcp.json`:

```json
{
  "mcpServers": {
    "bazarr": {
      "command": "bazarr-mcp",
      "env": {
        "BAZARR_BASE_URL": "http://localhost:6767",
        "BAZARR_API_KEY_FILE": "/run/secrets/bazarr-api-key"
      }
    }
  }
}
```

For Claude Code, pass the same variables with `-e`, as in
[Quick start](#quick-start).

Tool names are prefixed `bazarr_`, every tool has a closed input schema
(`additionalProperties: false`) and rejects unknown arguments, and the results
of read-only tools are capped at `max_response_bytes`. Destructive tools ask the
user to confirm through form elicitation when the client supports it. With the
default `confirm_destructive = "auto"`, clients without it run them directly;
`"require"` refuses them instead and `"off"` never asks. `--read-only` (or
`BAZARR_MCP_READ_ONLY=true`) hides and refuses every write tool. See the
[MCP crate README](crates/bazarr-mcp/README.md) for the tool groups and the
`[mcp]` settings.

## Configuration

The CLI, the MCP server and `Config::load` resolve each setting in this order,
highest first:

1. Command-line flag (`--base-url`, `--api-key`; `--read-only` for the MCP
   server)
2. `BAZARR_*` environment variable
3. `BAZARR_*_FILE` environment variable naming a file that holds the value
   (the API key only; the file is read at load time and trimmed)
4. `config.toml`
5. Built-in default

The config file is `--config <path>`, else `BAZARR_CONFIG`, else `config.toml`
under `bazarr/` in the platform configuration directory when it exists, else
`~/.config/bazarr/config.toml`. A default file may be missing, but one you name
must exist. See [`config.toml.example`](config.toml.example) for a commented
example.

| Key | Environment variable | Default |
| --- | --- | --- |
| `base_url` | `BAZARR_BASE_URL` | `http://localhost:6767` |
| `api_key` | `BAZARR_API_KEY` | none |
| `api_key_file` | `BAZARR_API_KEY_FILE` | none |
| `[log] level` | `BAZARR_LOG_LEVEL` | per binary, see [Logging](#logging) |
| `[http] timeout_secs` | `BAZARR_HTTP_TIMEOUT_SECS` | `30` |
| `[http] transfer_timeout_secs` | `BAZARR_HTTP_TRANSFER_TIMEOUT_SECS` | `300` |
| `[mcp] read_only` | `BAZARR_MCP_READ_ONLY` | `false` |
| `[mcp] max_response_bytes` | `BAZARR_MCP_MAX_RESPONSE_BYTES` | `65536` |
| `[mcp] confirm_destructive` | `BAZARR_MCP_CONFIRM_DESTRUCTIVE` | `"auto"` |

`api_key` and `api_key_file` are mutually exclusive in the file. Only the
winning API key source is read, so a lower layer's secret file is never opened,
and a blank winning key is an error. Proxy settings (`HTTP(S)_PROXY`,
`ALL_PROXY`) are ignored when the base URL's host is `localhost` or a loopback
address.

The base URL must be `http` or `https` with no username, password, query or
fragment; any path is kept as a prefix. `timeout_secs` bounds every request
except a subtitle upload, which `transfer_timeout_secs` bounds. Opening a
connection is limited to a fixed 10 seconds.

A malformed environment value, such as `BAZARR_HTTP_TIMEOUT_SECS=fast`, is an
error naming the variable rather than a silent fall-through; only a log level is
ignored with a warning, see [Logging](#logging). An invalid `config.toml` is
reported by line and column without quoting the file. An unknown key is an error
too, so a misspelled setting is never skipped. `bazarr` accepts the `[mcp]`
table without checking what it holds.

## Logging

Both binaries log to stderr, never stdout. `-v`/`--verbose` and `-q`/`--quiet`
adjust the level. For `bazarr`, `-q` silences logging, and each `-v` steps up
(`-v` warn, `-vv` info, `-vvv` debug, `-vvvv` trace). `bazarr-mcp` steps from
`info` (`-v` debug, `-vv` trace; `-q` warn, `-qq` error, `-qqq` off). Place the
flags before the subcommand: `bazarr -v status`.

The level resolves the same way in both binaries, highest first:

`RUST_LOG` > `-v`/`-q` (when passed) > `BAZARR_LOG_LEVEL` / `[log] level` > binary default

The default is errors only for `bazarr` and `info` for `bazarr-mcp`.
`BAZARR_LOG_LEVEL` and `[log] level` accept `trace`, `debug`, `info`, `warn`,
`error` or `off`; any other value is ignored with a one-line warning on stderr.
An invalid `RUST_LOG` is ignored with a warning too, and an empty one counts as
unset. Log lines are coloured only when stderr is a terminal and `NO_COLOR` is
unset. `bazarr` applies the resolved level to `bazarr_core`, `bazarr_catalog`
and `bazarr_cli`. `RUST_LOG` replaces that whole filter and uses the
[`tracing-subscriber` filter syntax](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html),
for example `RUST_LOG=bazarr_core=debug`. A word on its own must be a level:
write `bazarr_core=trace`, not `bazarr_core`.

## License

[MIT](LICENSE)
