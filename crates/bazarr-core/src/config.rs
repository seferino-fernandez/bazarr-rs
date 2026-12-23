//! Client settings and, with the `config` feature, their layered loading.
//!
#![cfg_attr(
    feature = "config",
    doc = "[`Config::load`] resolves each setting from the highest layer that supplies\n\
           it: an explicit [`ConfigOverrides`] value, then a non-empty `BAZARR_*`\n\
           environment variable, then `BAZARR_API_KEY_FILE` (API key only), then\n\
           `config.toml`, then the built-in default."
)]
#![cfg_attr(
    not(feature = "config"),
    doc = "Enable the `config` feature to load settings from `ConfigOverrides`,\n\
           `BAZARR_*` environment variables, `BAZARR_API_KEY_FILE`, and `config.toml`."
)]

#[cfg(feature = "config")]
mod load;
mod settings;
#[cfg(feature = "config")]
mod toml_error;

#[cfg(feature = "config")]
pub use load::{ConfigOverrides, default_config_path};
pub use settings::{Config, HttpConfig, LogConfig};
