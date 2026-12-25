# bazarr-core

Async Rust client library for the [Bazarr](https://www.bazarr.media) API.
Bazarr manages subtitles for the TV shows and movies tracked by Sonarr and
Radarr; this crate wraps its HTTP API with a typed client, layered
configuration, and a typed error model.

It powers the `bazarr-cli` terminal app and the `bazarr-mcp` Model Context
Protocol server.

## Features

- `BazarrClient`, an authenticated client that sends the API key as the
  `X-API-KEY` header on every request against a configurable base URL
  (default `http://localhost:6767`; every request path is prefixed with
  `/api`, e.g. `/api/system/status`).
- Layered `Config` loading (default `config` feature): CLI flag ->
  `BAZARR_*` env -> `BAZARR_*_FILE` secret files -> `config.toml` -> defaults.
  An unknown key in the file is an error. `Config::load_with_extension` also
  accepts the tables a caller names and hands them over from the same file
  read. The API key is a `secrecy::SecretString`.
- Typed records that keep the JSON Bazarr sent: `AsSent<T>` dereferences to the
  model `T` and serializes to that JSON, with the nulls, zero ids and unknown
  fields the model does not hold.
- Typed error model (`Error`) covering transport failures, unreadable or
  undecodable response bodies, API errors, and rate limiting (HTTP 429).
- Hand-written endpoint methods on resource handles covering system
  administration, libraries, wanted subtitles, provider search and
  throttling, subtitle operations, language profiles, history, and
  blacklists. Each one builds a call value and sends it through one private
  `send`, which unwraps Bazarr's `{"data": ...}` envelope where the endpoint
  uses one. Write methods return `()`: Bazarr answers them with no body.
  Recorded JSON fixtures cover every endpoint's decoding.

## Builder

`BazarrClient::builder()` takes the base URL, the API key and the request and
transfer timeouts. Only the key is required.

```rust
use bazarr_core::{BaseUrl, BazarrClient, SecretString};
use std::time::Duration;

let client = BazarrClient::builder()
    .base_url(BaseUrl::parse("http://bazarr.lan:6767")?)
    .api_key(SecretString::from("example-key"))
    .timeout(Duration::from_secs(10))
    .transfer_timeout(Duration::from_secs(120))
    .build()?;
assert!(format!("{client:?}").contains("http://bazarr.lan:6767/"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

The client it builds never follows a redirect, because the key header would be
forwarded to the redirect target; a 3xx response becomes `Error::Redirected`.
`.http_client(reqwest::Client)` sends through a client you built instead. The
key is then added to each request as a sensitive header, and that client must
not follow redirects either. With the `config` feature,
`BazarrClient::from_config(&config)` builds the same client from a loaded
`Config`.

A missing key is `Error::MissingApiKey`; an empty or whitespace-only key is
`Error::Config(ConfigError::BlankApiKey { .. })`.

## Resource handles

Endpoints are grouped by resource. Each accessor, such as `client.system()`,
`client.subtitles()` or `client.history()`, borrows the client and costs
nothing to create.

```rust,no_run
use bazarr_core::models::{LibraryQuery, SeriesSort};
use bazarr_core::{BazarrClient, SecretString};

# async fn run() -> bazarr_core::Result<()> {
let client = BazarrClient::builder()
    .api_key(SecretString::from("example-key"))
    .build()?;

let status = client.system().status().await?;
if let Some(version) = &status.bazarr_version {
    println!("Bazarr {version}");
}
let series = client
    .series()
    .list(&LibraryQuery::<SeriesSort>::default())
    .await?;
println!("{} series", series.data.len());
# Ok(())
# }
```

## Raw request

`client.request(method, segments)` reaches a route no typed method covers. The
segments are appended under the base URL's path, so `["api", "system",
"status"]` addresses `/bazarr/api/system/status` for a base URL of
`http://host/bazarr`. Add a query with `.query(..)` and a body with `.form(..)`
or `.json(..)`, then finish with `.send::<T>()`, which decodes the whole JSON
body, or `.send_empty()`. The request goes through the same transport, status
mapping and API key masking in errors as a typed call. Logs name it `raw`
instead of its path.

```rust,no_run
use bazarr_core::{BazarrClient, Method, SecretString};

# async fn run() -> bazarr_core::Result<()> {
let client = BazarrClient::builder()
    .api_key(SecretString::from("example-key"))
    .build()?;

let status: serde_json::Value = client
    .request(Method::GET, ["api", "system", "status"])
    .send()
    .await?;
println!("{}", status["data"]["bazarr_version"]);
# Ok(())
# }
```

## Cancellation

Dropping a client future aborts its HTTP request. A read can be sent
again. A write may already have reached Bazarr before the future was dropped,
just as it may have when a request times out: when a write fails, check
`Error::outcome_unknown()` and read the state back before retrying.

## Example

```rust,no_run
# #[cfg(feature = "config")]
# async fn run() -> bazarr_core::Result<()> {
use bazarr_core::{BazarrClient, Config, ConfigOverrides};

let config = Config::load(ConfigOverrides::default())?;
let client = BazarrClient::from_config(&config)?;

let status = client.system().status().await?;
if let Some(version) = &status.bazarr_version {
    println!("Bazarr {version}");
}
# Ok(())
# }
```

Set the API key via `BAZARR_API_KEY`, `BAZARR_API_KEY_FILE`, or `api_key` in `config.toml`.

## Cargo features

- `config` (default) loads `Config` from `config.toml` and the `BAZARR_*`
  environment, and provides the `env` module, `Config::load`, and
  `BazarrClient::from_config`. It brings in `toml` and `dirs`; without it,
  configure `BazarrClient::builder()` directly.
- `schema` derives `schemars::JsonSchema` for the public API models, so
  another protocol can advertise response schemas without making `schemars` a
  default dependency.
- `clap` derives `clap::ValueEnum` for the input enums the CLI uses. Library
  consumers do not depend on `clap` unless they opt in.
- `test-util` provides the in-memory transport and request-recording helpers in
  `testing`. They support adapter tests and are not covered by semver.

## Modules

- `client` holds `BazarrClient`, its builder, the resource handles and the raw
  `Request`. The crate root re-exports the client, `Request`, `Method`,
  `Error`, `ApiError`, `Result`, `BaseUrl`, `SecretString` and `ExposeSecret`,
  plus `Config` and `ConfigOverrides` with the `config` feature.
- `models` holds every model and input type, grouped by domain in the source
  (library, subtitles, providers, history, blacklist, system, shared, ids,
  paging).
- `prelude` re-exports the client, `Error`, `Result`, the id types and
  `MediaTarget`, `MediaRef` and `MediaKind` for `use bazarr_core::prelude::*`.
- `config` and `env` load connection settings.
- `error` describes transport, server, configuration and input failures in one
  `Error`. Input types report `Error::InvalidInput` from their constructors.
  `Error::public_message` gives text safe to show a user or an agent, and
  `Error::outcome_unknown` tells whether a failed write may have taken effect.

## License

[MIT](https://github.com/seferino-fernandez/bazarr-rs/blob/main/LICENSE)
