# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/seferino-fernandez/bazarr-rs/compare/v0.1.0...v0.2.0) - 2026-12-24

### Changed

- `bazarr_list_subtitles_cues` returns 100 cues by default instead of 200, so ordinary files fit the default response limit
- the HTTP client uses HTTP/1.1 and gzip only; HTTP/2, Brotli and Deflate support is removed
- CLI JSON lists keys in model order instead of alphabetical order

### Fixed

- [**breaking**] return Bazarr's data unchanged and speed up startup and logs ([#2](https://github.com/seferino-fernandez/bazarr-rs/pull/2))

### Performance

- skip loading CA certificates for `http` servers when no proxy may apply
- `bazarr_list_system_logs` decodes only the requested page
