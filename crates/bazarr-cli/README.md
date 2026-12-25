# bazarr-cli

Terminal CLI for the Bazarr API, built on [bazarr-core](https://github.com/seferino-fernandez/bazarr-rs/tree/main/crates/bazarr-core).

The CLI shares authentication, configuration, request handling, and typed
responses with `bazarr-core`. It can inspect and manage libraries, subtitles,
providers, language profiles, history, and server jobs. Output is available as
human-readable tables, JSON, or CSV for use in scripts.

Run `bazarr --help` for the command tree and `bazarr <command> --help` for a
command's arguments.

## Build

```shell
cargo build --release -p bazarr-cli
```

The binary is written to `target/release/bazarr`. Add it to your `PATH` or invoke it directly.

## Commands

| Command       | Description                                                                         |
| ------------- | ----------------------------------------------------------------------------------- |
| `status`      | Show upstream Bazarr server status.                                                 |
| `search`      | Search series and movies by title.                                                  |
| `system`      | Health, tasks, logs, jobs, backups, announcements; test webhook; browse filesystem. |
| `library`     | Search series and movies by title (`library search`).                               |
| `series`      | Browse series, run series-level actions, and set or clear language profiles.        |
| `episodes`    | Browse episodes, wanted episodes, history, and episode subtitles or blacklists.     |
| `movies`      | Browse movies, wanted movies, history, profiles, and movie subtitles or blacklists. |
| `history`     | Show aggregated subtitle-event history statistics.                                  |
| `subtitles`   | Synchronize, translate, modify, extract, or inspect subtitles.                      |
| `profiles`    | List configured language profiles (`profiles list`).                                |
| `languages`   | List configured languages and codes (`languages list`).                             |
| `providers`   | Inspect or reset provider throttling.                                               |
| `completions` | Generate a shell completion script.                                                 |
| `man`         | Generate ROFF man pages into a directory.                                           |

Server status:

```shell
bazarr status
```

`status` calls `/api/system/status` and prints the app and package versions,
connected Sonarr and Radarr versions, OS, Python version, database engine and
migration, install and configuration directories, start time, timezone, and
CPU core count.

Lists Bazarr pages take `--page` (from 1, default 1) and `--page-size` (1 to
1000, default 50), and table output ends with a `Page P of T (N records)`
footer, except for blacklists, whose size Bazarr does not report.

The wanted and history lists can keep only the ids given with `--episode-id` or
`--movie-id` (repeatable on the wanted lists). They then return every match,
unless you give `--page` or `--page-size`, and count just the matches:

```shell
bazarr episodes wanted list --page 2 --page-size 25
bazarr episodes wanted list --episode-id 10 --episode-id 11
bazarr movies wanted list --movie-id 4
```

`providers list` and `languages list` take `--history` to list the providers or
languages seen in subtitle history instead of live status or the configured
table. History providers show status `History` and retry `-`; history languages
always show `Enabled` as `No`:

```shell
bazarr providers list --history
bazarr languages list --history
```

`history stats --time-frame week|month|trimester|year` is optional; when
omitted, no time frame is sent and Bazarr uses `month`.

## Output formats

`-o`/`--output table|json|csv` (default: `table`, also when piped) is a global flag
accepted by every command.
Logs go to stderr, so stdout carries only structured data when `--output json` or
`--output csv` is active, which makes it safe to pipe.

```shell
bazarr --output json status | jq '.bazarr_version'
bazarr --output csv status > status.csv
```

JSON holds each record exactly as Bazarr sent it: the same fields in the same
order, with empty (`null`) and unknown ones included. Tables and CSV show the most
useful columns. A history row's `action` is a number in JSON and its name, such as
`Download`, in a table or CSV.

Bazarr's text is printed as Bazarr sent it, escape codes included, so a title
that holds terminal codes can recolour or clear your terminal.

Write commands (actions, subtitle grab/download/upload/delete, blacklist changes, profile
changes, task runs, job control, and so on) print a receipt: the operation that ran and
the ids it targeted. Under `table` it is one line, such as
`Done set_profile for series 5, 6`. Under `--output csv` it is a header and one row,
`operation,ids,count,queued`, with the ids joined by `;`. Under `--output json` it is
an object, so scripts can parse every command's output:

```shell
bazarr --output json series set-profile 5 6 --profile-id 2 | jq .
# {
#   "operation": "set_profile",
#   "seriesIds": [5, 6],
#   "count": 2,
#   "queued": false
# }
```

`queued` is `true` when what you asked for has not happened yet: Bazarr accepts a
subtitle download, grab, upload, sync, translate or extract, `search-missing`,
`search-wanted`, a backup or a task run and does it later. The table line then
starts with `Queued` instead of `Done`, stderr gets
``bazarr: note: accepted, not done yet; see `bazarr system jobs list` `` after the output, and the
command exits with status 4.

`completions` writes a script, so it rejects `--output json` and `--output csv` with a
usage error, as does `man`.

## Destructive commands

Commands that perform a destructive operation,
such as deleting subtitles, changing the blacklist, syncing or modding a subtitle in
place, running a system task, clearing logs, emptying or deleting jobs, deleting a
backup, and clearing a language profile, ask for confirmation before they send anything. Each one says so in
its `--help`.

When stdin and stderr are both a terminal, the command names the operation on
stderr and asks `Proceed? [y/N]`. Only `y` or `yes` (any case) proceeds; anything else, including an
empty answer, aborts and sends nothing.

The global `--yes` / `-y` flag skips the question. It is accepted before or after the
subcommand:

```shell
bazarr system jobs empty failed --yes
```

**Scripts and CI must pass `--yes`.** When stdin or stderr is not a terminal and
`--yes` is absent, a destructive command fails closed: it sends no request, prints
`<operation> is destructive; pass --yes to run it non-interactively` on stderr, and
exits with status 2. Declining an interactive `[y/N]` prompt aborts and exits with
status 1. Every other command, such as `set-profile --profile-id`,
`subtitles translate`, `subtitles extract`, or `system jobs force-start`, runs without
the flag.

## Configuration

Config file default location: `~/.config/bazarr/config.toml`
(override with `--config <PATH>` or `BAZARR_CONFIG`).

Resolution precedence (highest first): CLI flag, then `BAZARR_*` env, then `BAZARR_*_FILE` env, then `config.toml`, then built-in defaults.

| Flag / Env                       | Description                                            |
| --------------------------------- | ------------------------------------------------------ |
| `--base-url` / `BAZARR_BASE_URL`  | Upstream Bazarr base URL (default `http://localhost:6767`). |
| `--api-key` / `BAZARR_API_KEY`   | API key sent as the `X-Api-Key` header.                 |
| `BAZARR_API_KEY_FILE`            | Path to a file containing the API key.                  |
| `--config` / `BAZARR_CONFIG`     | Path to `config.toml`.                                  |
| `BAZARR_LOG_LEVEL`               | Log level: `trace`, `debug`, `info`, `warn`, `error`, `off` (default: errors only; see below). |
| `BAZARR_HTTP_TIMEOUT_SECS`       | Seconds a request may take (default `30`).              |
| `BAZARR_HTTP_TRANSFER_TIMEOUT_SECS` | Seconds a subtitle upload may take (default `300`). |

`BAZARR_LOG_LEVEL` overrides config `[log] level`. Log level precedence,
highest first:

`RUST_LOG` > `-v`/`-q` (when passed) > `BAZARR_LOG_LEVEL` / config `[log] level` > default (errors only)

An invalid `BAZARR_LOG_LEVEL` or `[log] level` is ignored with a one-line
warning on stderr, and the CLI falls back to errors only. An invalid `RUST_LOG`,
such as a word on its own that is not a level, is ignored with a warning too, and
an empty one counts as unset. Without `RUST_LOG`, the level applies to
`bazarr_core`, `bazarr_catalog` and `bazarr_cli`. Log lines go to stderr,
coloured only when stderr is a terminal and `NO_COLOR` is unset.

Prefer `BAZARR_API_KEY` or config over `--api-key` to avoid exposing the key in
process listings (e.g. `ps`).

See [config.toml.example](https://github.com/seferino-fernandez/bazarr-rs/blob/main/config.toml.example) for all fields and defaults.
