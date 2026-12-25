# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/seferino-fernandez/bazarr-rs/compare/v0.1.0...v0.2.0) - 2026-12-25

Data from Bazarr now reaches you exactly as Bazarr sent it, and commands that change
something say what they did. Details are in
[#2](https://github.com/seferino-fernandez/bazarr-rs/pull/2) and
[#4](https://github.com/seferino-fernandez/bazarr-rs/pull/4).

### Breaking changes

- JSON output and MCP results hold each record as Bazarr sent it. A history `action` is a number (`1`, before `{"code": 1, "label": "Download"}`), a profile's `originalFormat` is as sent, and tags are objects (`{"tag": "4k"}`, before `"4k"`). Tables and CSV still show the action's name.
- Values that look like credentials are no longer masked in Bazarr's data. Your API key is still masked in errors and kept out of logs.
- Subtitle download, upload and grab, `search-missing`, `search-wanted` and task runs now say that Bazarr has only accepted the work, and `bazarr` exits with status 4. Sync, translate, extract and backups already did.
- `bazarr` exits with status 2 instead of 1 for an unknown history action or an upload file that cannot be read.
- `system tasks run` asks for confirmation, so scripts need `--yes`.
- An unknown key in `config.toml`, a named config file that cannot be read, a zero timeout and an environment value that is not valid Unicode are errors.
- A word on its own in `RUST_LOG` must be a level: write `bazarr_core=trace`, not `bazarr_core`.
- `subtitles apply-mod` accepts only real mods. `translate`, `sync` and `extract` ran that other operation.
- Series ids together with episode ids, and empty id lists, are refused.
- `bazarr-mcp`: `-v` is debug and `-vv` trace; `-q` is warn, `-qq` error and `-qqq` off.
- `bazarr-mcp`: `bazarr_list_subtitles_cues` returns 100 cues by default instead of 200, which often went over the response limit.
- `bazarr-core`: reads return `AsSent<T>`, `Error::NotFound` is now `BackupNotDeleted`, the `redact` module is gone, and `EpisodeSelector`, `Paging` and `Config::load_with_extension` changed. The description of [#5](https://github.com/seferino-fernandez/bazarr-rs/pull/5) lists more API changes.

### Added

- An MCP confirmation prompt shows the operation, what it does to your data and every argument.
- `bazarr-core`: `Error::response()` returns what Bazarr answered, and `Logs::list_window` returns one page of the log.

### Changed

- On Linux, a short command such as `system ping` takes about half the time when Bazarr is on a plain `http` address, and `bazarr-mcp` starts about a third faster.
- A page of a long log over MCP takes between a third and a half of the time it did.
- `bazarr` is about 0.9 MB smaller on Linux.

### Fixed

- JSON output and MCP results lost nulls, zero ids and fields that this project had no model for, such as an announcement's `date`.
- Errors dropped or replaced Bazarr's own text for a refused key, a rate limit and a failed backup delete.
- `history list` for one episode or movie lost rows after the first page and gave a wrong total.
- Over MCP, deleting one blacklist entry with `all` also set cleared the whole blacklist.
- `bazarr` could skip a write and still exit 0 when nothing was reading its stderr.
- `bazarr-mcp` crashed at its first log line when stderr could not be written.
- `bazarr-mcp` reported a write as failed when its receipt was over the size limit, although Bazarr had done the work.
- `bazarr-mcp` still sent a destructive call that the client had cancelled.
- `bazarr-mcp` asked for confirmation of calls that could never run.
- Part of the API key could stay visible in an error when Bazarr's reply was cut in the middle of it.
- An invalid `RUST_LOG` turned logs off without a warning.
- A destructive command with stderr sent to a file looked hung; it now fails and names `--yes`.
- Cue times lost their milliseconds, the start time in `status` was in the wrong time zone, and tables were squeezed on terminals that report no width.
- The help and the MCP prompt now say that `remove_HI` replaces the language's normal subtitle file.
