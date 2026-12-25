# bazarr-mcp

MCP server exposing the Bazarr API as tools for LLM clients.

Built on [rmcp](https://github.com/modelcontextprotocol/rust-sdk) 3.x and [bazarr-core](https://github.com/seferino-fernandez/bazarr-rs/tree/main/crates/bazarr-core).

Implements the MCP [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28)
specification, and negotiates down to every earlier version `rmcp` supports.

## Transport

`bazarr-mcp` speaks MCP over stdio: an MCP client such as Claude Desktop or
Claude Code launches it as a local process and exchanges JSON-RPC over its
standard input and output. It runs as the local user, so its tools can do
anything that user's Bazarr API key allows. Tool results are structured JSON.
A configurable size limit bounds the results of the read-only tools; a write
always returns its result.

Run `bazarr-mcp --help` for configuration options.

| Negotiated version     | Behavior                                                                                                                                                       |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `2026-07-28`           | Stateless: each request carries its lifecycle metadata in `_meta`. Results carry `resultType`, and `tools/list` carries SEP-2549 `ttlMs` / `cacheScope` hints. |
| `2025-11-25` and older | `initialize` handshake. Legacy wire shape preserved - no `resultType`.                                                                                         |

### Read-only mode

Enable with `--read-only`, `BAZARR_MCP_READ_ONLY=true`, or `read_only = true`
under `[mcp]` in `config.toml`. Precedence is flag > environment > file >
default (`false`); the flag can only turn the mode on. Invalid non-empty
`BAZARR_MCP_READ_ONLY` values fail configuration loading; an empty value is ignored.
Only tools advertised as read-only are listed and callable. Hidden write tools
are refused before confirmation or any upstream request.

### Destructive tools

`confirm_destructive` under `[mcp]` (or `BAZARR_MCP_CONFIRM_DESTRUCTIVE`)
sets when destructive tools are confirmed:

| Mode             | Client supports form elicitation | Client cannot confirm                                  |
| ---------------- | -------------------------------- | ------------------------------------------------------ |
| `auto` (default) | asked to confirm                 | the call runs                                          |
| `require`        | asked to confirm                 | refused with `confirmation_unavailable:`, Bazarr untouched |
| `off`            | the call runs                    | the call runs                                          |

A client supports form elicitation when it speaks MCP 2025-06-18+ and
advertises form elicitation:

- On MCP `2026-07-28+`, confirmation uses a stateless two-round `input_required`
  / `requestState` flow. A confirmation expires after five minutes, is bound to
  the tool and its arguments, and can be accepted once: resubmitting it is
  refused with `confirmation_replayed:`. A declined confirmation can be answered
  again.
- On MCP `2025-06-18` through `2025-11-25`, confirmation uses an interactive
  server-to-client `elicitation/create` form request with a five-minute timeout.
  Declining, canceling, timing out, or failing returns `confirmation_declined:`.

The prompt names the operation, says what it does to your data and lists every
argument of the call. It says the change cannot be undone only when Bazarr keeps
nothing to restore from.

Once a call is cancelled, nothing more is sent to Bazarr for it, even if its
prompt is accepted afterwards. A request that was already sent cannot be taken
back, so Bazarr may still carry it out.

Before anyone is asked, a call with an unknown argument key, an argument that
does not decode or arguments that do not fit together, such as an episode
without its `series_id`, is refused with `invalid_arguments:`.

Invalid non-empty `BAZARR_MCP_CONFIRM_DESTRUCTIVE` and
`BAZARR_MCP_MAX_RESPONSE_BYTES` values fail configuration loading; empty values
are ignored.

## Quick start

Register the `bazarr-mcp` binary with your MCP client as a stdio server, with
`BAZARR_BASE_URL` and `BAZARR_API_KEY_FILE` or `BAZARR_API_KEY` set in its
environment (or in `config.toml`). Without an API key it exits at startup. For
Claude Code, read-only to start with:

```shell
claude mcp add bazarr \
  -e BAZARR_BASE_URL=http://localhost:6767 \
  -e BAZARR_API_KEY_FILE=/path/to/bazarr-api-key \
  -e BAZARR_MCP_READ_ONLY=true \
  -- bazarr-mcp
```

Run by hand, it waits for JSON-RPC on standard input:

```bash
bazarr-mcp
```

## Logging verbosity

`-v`/`--verbose` and `-q`/`--quiet` step up and down from `info` (`-v` debug,
`-vv` trace; `-q` warn, `-qq` error, `-qqq` off). Level precedence, highest first:

`RUST_LOG` > `-v`/`-q` (when passed) > `BAZARR_LOG_LEVEL` / config `log.level` > default (`info`)

So `bazarr-mcp -q` quiets a run without touching config, while
config / `BAZARR_LOG_LEVEL` still apply when no flag is given.

An invalid level or `RUST_LOG` is ignored with a one-line warning on stderr, and
an empty `RUST_LOG` counts as unset. A word on its own in `RUST_LOG` must be a
level, such as `debug`; for one crate, write `bazarr_core=debug`.

## Tools

Tools are grouped by capability:

- System status, health, releases, tasks, logs, background jobs, backups,
  announcements, the external webhook test, and filesystem browsers that show
  directories as Bazarr, Sonarr or Radarr sees them, for path-mapping diagnosis.
- Series, episodes, movies, wanted subtitles, languages, and profiles, plus
  title search across series and movies.
- Provider search, result selection, and provider-throttle management.
- Subtitle download, upload, deletion, synchronization, translation,
  modification, embedded-subtitle extraction, and media-track inspection.
- Subtitle history, statistics, and blacklist management.

A tool that serves both series and movies, or both episodes and movies, is one
tool keyed by a required `media_type`, such as `bazarr_list_library` with
`media_type: "series"` or `"movie"`. Its per-kind ids and filters are flat and
optional, and one given for the other kind is refused before any request.

Every tool name begins with `bazarr_`. MCP discovery provides the complete tool
list, JSON input schemas, and each tool's `readOnlyHint`, `destructiveHint`,
`idempotentHint` and `openWorldHint`, all taken from the operation's policy
preset in `bazarr-catalog`.

Every write tool except the webhook test returns a receipt, such as
`{"operation": "set_profile", "seriesIds": [5, 6], "count": 2,
"queued": false}`. A receipt with `queued: true` means Bazarr accepted the work but
has not done it yet, and adds a text block pointing at `bazarr_list_system_jobs`.

## Shell completions

`bazarr-mcp` supports static completions for bash, elvish, fish, nushell,
powershell, and zsh, plus dynamic completions for every shell except nushell.

Static: generate a script and install it where your shell looks for it

```shell
bazarr-mcp completions zsh > ~/.zsh/completions/_bazarr-mcp
```

```shell
bazarr-mcp completions nushell > ~/.config/nushell/completions/bazarr-mcp.nu
```

Dynamic: let the binary drive completions at runtime (re-source after upgrades)

```shell
echo 'source <(COMPLETE=zsh bazarr-mcp)' >> ~/.zshrc
```

Running `bazarr-mcp` with no subcommand still starts the server as usual.

## Man pages

Generate ROFF man pages for the server and every subcommand into a directory
(created if missing):

```shell
bazarr-mcp man ./man
man -l ./man/bazarr-mcp.1
```

## Configuration

Config file default: `~/.config/bazarr/config.toml` (or `--config` / `BAZARR_CONFIG`).

| Variable                         | Description                                                      |
| -------------------------------- | ---------------------------------------------------------------- |
| `BAZARR_BASE_URL`                | Upstream API base URL                                            |
| `BAZARR_API_KEY`                 | API key sent as `X-Api-Key`                                      |
| `BAZARR_API_KEY_FILE`            | Path to a file containing the API key                            |
| `BAZARR_MCP_READ_ONLY` | Expose and allow only read-only tools (default: `false`) |
| `BAZARR_MCP_CONFIRM_DESTRUCTIVE` | When destructive tools are confirmed: `auto`, `require` or `off` (default: `auto`) |
| `BAZARR_MCP_MAX_RESPONSE_BYTES`  | Cap on the result of a read-only tool: the whole serialized result in bytes (default: 65536) |

The upload tools read `file_path` on the host running the server. The file must
have a Bazarr subtitle extension, be a regular file, and be at most 2 MiB.

See [config.toml.example](https://github.com/seferino-fernandez/bazarr-rs/blob/main/config.toml.example) for all available fields.
