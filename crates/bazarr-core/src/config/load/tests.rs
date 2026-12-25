use super::{ConfigOverrides, default_config_path};
use crate::Config;
use crate::env::MapEnv;
use crate::error::{ConfigError, Error};
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use std::assert_matches;
#[cfg(unix)]
use std::ffi::OsString;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;

fn at(path: &Path) -> ConfigOverrides {
    ConfigOverrides {
        config: Some(path.to_path_buf()),
        ..ConfigOverrides::default()
    }
}

/// Keeps the developer's own config file out of a test.
fn empty_config() -> ConfigOverrides {
    at(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/empty.toml"
    )))
}

fn overrides_with_key(key: &str) -> ConfigOverrides {
    ConfigOverrides {
        api_key: Some(SecretString::from(key)),
        ..empty_config()
    }
}

fn api_key_of(config: &Config) -> &str {
    config.api_key.as_ref().unwrap().expose_secret()
}

fn config_error(error: Error) -> ConfigError {
    let Error::Config(config) = error else {
        panic!("expected a configuration error, got {error:?}");
    };
    config
}

/// Writes `text` as a config file in `dir` and returns overrides naming it.
fn file(dir: &tempfile::TempDir, text: &str) -> ConfigOverrides {
    let path = dir.path().join("config.toml");
    std::fs::write(&path, text).unwrap();
    at(&path)
}

#[derive(Debug, Default, Deserialize)]
struct Extension {
    #[serde(default)]
    adapter: AdapterSettings,
}

#[derive(Debug, Default, Deserialize)]
struct AdapterSettings {
    enabled: bool,
}

/// Loads core's settings and the `[adapter]` table without any environment.
fn load_adapter(overrides: ConfigOverrides) -> crate::Result<(Config, Extension)> {
    Config::load_with_extension(overrides, &MapEnv::new(), &["adapter"])
}

#[test]
fn defaults_apply_when_nothing_is_configured() {
    let config = Config::load_with_env(empty_config(), &MapEnv::new()).unwrap();
    assert_eq!(config.base_url.as_str(), "http://localhost:6767/");
    assert!(config.api_key.is_none());
    assert_eq!(config.log.level, None);
    assert_eq!(config.http.timeout, Duration::from_secs(30));
    assert_eq!(config.http.transfer_timeout, Duration::from_secs(300));
}

#[test]
fn a_toml_error_never_quotes_the_api_key_from_the_file() {
    let dir = tempfile::tempdir().unwrap();
    for text in [
        "api_key = \"leak-me\"\nbase_url = \n",
        "api_key = \"leak-me\"\n[http\n",
        "api_key = leak-me\n",
        "[http]\ntimeout_secs = \"leak-me\"\n",
        "\"leak-me\" = 1\n",
        "[http]\n\"leak-me`, expected `x\" = 1\n",
    ] {
        let error = Config::load_with_env(file(&dir, text), &MapEnv::new()).unwrap_err();
        let rendered = format!("{error} {error:?} {error:#}");
        assert!(!rendered.contains("leak-me"), "{text:?} gave {rendered}");
        assert_matches!(&error, Error::Config(ConfigError::Toml { .. }), "{text:?}");
    }
}

#[test]
fn a_toml_error_names_the_file_line_and_column() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(
        &dir,
        "base_url = \"http://h\"\n[http]\ntimeout_secs = true\n",
    );
    let path = overrides.config.clone().unwrap();
    let error = config_error(Config::load_with_env(overrides, &MapEnv::new()).unwrap_err());
    let ConfigError::Toml {
        path: named,
        line,
        column,
        message,
    } = error
    else {
        panic!("expected a TOML error, got {error:?}");
    };
    assert_eq!(named, path);
    assert_eq!((line, column), (Some(3), Some(16)));
    assert!(message.contains("expected a nonzero u64"), "{message}");
}

#[test]
fn an_unknown_key_is_an_error_with_its_position() {
    let top_level = "unknown key, expected one of `base_url`, `api_key`, `api_key_file`, \
                     `log`, `http`, `adapter`";
    let dir = tempfile::tempdir().unwrap();
    for (text, position, expected) in [
        ("colour = \"blue\"\n", (1, 1), top_level),
        ("[log]\n[other]\n[another]\n", (2, 2), top_level),
        (
            "[http]\nretries = 3\n",
            (2, 1),
            "unknown key, expected `timeout_secs` or `transfer_timeout_secs`",
        ),
        (
            "[log]\nlevel = \"warn\"\nlevels = \"debug\"\n",
            (3, 1),
            "unknown key, expected `level`",
        ),
    ] {
        let error = load_adapter(file(&dir, text)).unwrap_err();
        let ConfigError::Toml {
            line,
            column,
            message,
            ..
        } = config_error(error)
        else {
            panic!("expected a TOML error for {text:?}");
        };
        assert_eq!(line.zip(column), Some(position), "{text:?}");
        assert_eq!(message, expected, "{text:?}");
    }
}

#[test]
fn a_table_is_accepted_only_from_a_caller_that_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "[adapter]\nenabled = true\n");
    let error = Config::load_with_env(overrides.clone(), &MapEnv::new()).unwrap_err();
    assert_matches!(
        config_error(error),
        ConfigError::Toml { .. },
        "the table was not named"
    );
    load_adapter(overrides).unwrap();

    let shared_with_the_mcp_server = file(&dir, "[mcp]\nread_only = true\n");
    Config::load_with_env(shared_with_the_mcp_server, &MapEnv::new()).unwrap();
}

#[test]
fn an_invalid_timeout_variable_is_a_typed_error_naming_it() {
    for var in [
        "BAZARR_HTTP_TIMEOUT_SECS",
        "BAZARR_HTTP_TRANSFER_TIMEOUT_SECS",
    ] {
        for value in ["fast", "-1", "0"] {
            let env = MapEnv::new().with(var, value);
            let error = Config::load_with_env(empty_config(), &env).unwrap_err();
            assert_eq!(
                config_error(error),
                ConfigError::InvalidEnv {
                    var,
                    expected: "a whole number of seconds, at least 1"
                },
                "{value}"
            );
        }
    }
}

#[test]
fn a_zero_timeout_in_the_file_is_an_error_with_its_position() {
    let dir = tempfile::tempdir().unwrap();
    for key in ["timeout_secs", "transfer_timeout_secs"] {
        let overrides = file(&dir, &format!("[http]\n{key} = 0\n"));
        let error = Config::load_with_env(overrides, &MapEnv::new()).unwrap_err();
        assert_matches!(
            config_error(error),
            ConfigError::Toml { line: Some(2), column: Some(column), .. }
                if column == key.len() + 4,
            "{key}"
        );
    }
}

#[test]
fn timeouts_come_from_the_file_and_the_environment_wins() {
    let dir = tempfile::tempdir().unwrap();
    let text = "[http]\ntimeout_secs = 5\ntransfer_timeout_secs = 60\n";
    let from_file = Config::load_with_env(file(&dir, text), &MapEnv::new()).unwrap();
    assert_eq!(from_file.http.timeout, Duration::from_secs(5));
    assert_eq!(from_file.http.transfer_timeout, Duration::from_secs(60));

    let env = MapEnv::new()
        .with("BAZARR_HTTP_TIMEOUT_SECS", "7")
        .with("BAZARR_HTTP_TRANSFER_TIMEOUT_SECS", "")
        .with("BAZARR_HTTP_CONNECT_TIMEOUT_SECS", "fast");
    let from_env = Config::load_with_env(file(&dir, text), &env).unwrap();
    assert_eq!(from_env.http.timeout, Duration::from_secs(7));
    assert_eq!(from_env.http.transfer_timeout, Duration::from_secs(60));
}

#[test]
fn a_named_config_file_that_cannot_be_read_is_an_error_naming_it() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.toml");
    for path in [missing.as_path(), dir.path()] {
        let kind = std::fs::read_to_string(path).unwrap_err().kind();
        let env = MapEnv::new().with("BAZARR_CONFIG", path.to_str().unwrap());
        for (source, loaded) in [
            ("--config", Config::load_with_env(at(path), &MapEnv::new())),
            (
                "BAZARR_CONFIG",
                Config::load_with_env(ConfigOverrides::default(), &env),
            ),
        ] {
            assert_eq!(
                config_error(loaded.unwrap_err()),
                ConfigError::File {
                    path: path.to_path_buf(),
                    kind
                },
                "{source}"
            );
        }
    }
}

#[test]
fn a_missing_winning_env_key_file_names_the_variable_and_the_path() {
    let env = MapEnv::new().with("BAZARR_API_KEY_FILE", "/nonexistent");
    let error = config_error(Config::load_with_env(empty_config(), &env).unwrap_err());
    assert_eq!(
        error,
        ConfigError::SecretFile {
            source: "BAZARR_API_KEY_FILE",
            path: PathBuf::from("/nonexistent"),
            kind: std::io::ErrorKind::NotFound,
        }
    );
    let rendered = error.to_string();
    assert!(rendered.contains("BAZARR_API_KEY_FILE"), "{rendered}");
    assert!(rendered.contains("/nonexistent"), "{rendered}");
}

#[cfg(unix)]
#[test]
fn a_variable_that_is_not_unicode_does_not_count_as_unset() {
    let value: OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'/', 0xff]);
    let load = |var: &str, overrides| {
        let env = MapEnv::new().with(var, value.clone());
        Config::load_with_env(overrides, &env)
    };
    for var in [
        "BAZARR_BASE_URL",
        "BAZARR_API_KEY",
        "BAZARR_HTTP_TIMEOUT_SECS",
    ] {
        assert_eq!(
            config_error(load(var, empty_config()).unwrap_err()),
            ConfigError::InvalidEnv {
                var,
                expected: "valid Unicode"
            }
        );
    }

    // A path need not be Unicode, so it is used as it is.
    let config_file = load("BAZARR_CONFIG", ConfigOverrides::default()).unwrap_err();
    assert_matches!(
        config_error(config_file),
        ConfigError::File { path, .. } if path == Path::new(&value)
    );
    let key_file = load("BAZARR_API_KEY_FILE", empty_config()).unwrap_err();
    assert_matches!(
        config_error(key_file),
        ConfigError::SecretFile { path, .. } if path == Path::new(&value)
    );

    // An adapter ignores an unknown level with a warning, so it has to see it.
    let config = load("BAZARR_LOG_LEVEL", empty_config()).unwrap();
    assert_eq!(config.log.level.as_deref(), Some("/\u{fffd}"));
}

#[test]
fn a_missing_winning_toml_key_file_names_the_key_and_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "api_key_file = \"/nonexistent/key\"\n");
    let error = config_error(Config::load_with_env(overrides, &MapEnv::new()).unwrap_err());
    assert_matches!(
        &error,
        ConfigError::SecretFile { source: "api_key_file", path, .. }
            if path == Path::new("/nonexistent/key")
    );
}

#[test]
fn the_default_path_prefers_an_existing_platform_file() {
    let config_dir = tempfile::tempdir().unwrap();
    let platform = config_dir.path().join("bazarr").join("config.toml");
    std::fs::create_dir_all(platform.parent().unwrap()).unwrap();
    std::fs::write(&platform, "").unwrap();
    assert_eq!(
        default_config_path(Some(config_dir.path()), Some(Path::new("/home/me"))),
        Some(platform)
    );
}

/// A link to itself cannot be followed, like a file in a directory the user
/// may not search. Falling back to another file would hide that.
#[cfg(unix)]
#[test]
fn the_default_path_keeps_a_platform_file_that_cannot_be_checked() {
    let config_dir = tempfile::tempdir().unwrap();
    let platform = config_dir.path().join("bazarr").join("config.toml");
    std::fs::create_dir_all(platform.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&platform, &platform).unwrap();
    assert_eq!(
        default_config_path(Some(config_dir.path()), Some(Path::new("/home/me"))),
        Some(platform)
    );
}

#[test]
fn the_default_path_falls_back_to_home_without_a_platform_file() {
    let config_dir = tempfile::tempdir().unwrap();
    let home = Path::new("/home/me");
    let expected = Some(PathBuf::from("/home/me/.config/bazarr/config.toml"));
    assert_eq!(
        default_config_path(Some(config_dir.path()), Some(home)),
        expected
    );
    assert_eq!(default_config_path(None, Some(home)), expected);
}

#[test]
fn the_default_path_is_unknown_without_either_directory() {
    assert_eq!(default_config_path(None, None), None);
}

#[test]
fn an_extension_shares_the_one_file_read_with_core() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "api_key = \"file-key\"\n[adapter]\nenabled = true\n");
    let (config, extension) = load_adapter(overrides).unwrap();
    assert_eq!(api_key_of(&config), "file-key");
    assert!(extension.adapter.enabled);
}

#[test]
fn an_extension_defaults_when_its_table_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    for overrides in [empty_config(), file(&dir, "[log]\nlevel = \"warn\"\n")] {
        let file = overrides.config.clone();
        let (_, extension) = load_adapter(overrides).unwrap();
        assert!(!extension.adapter.enabled, "{file:?}");
    }
}

#[test]
fn an_extension_value_of_the_wrong_type_is_located_and_masked() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "[adapter]\nenabled = \"maybe\"\n");
    let error = load_adapter(overrides).unwrap_err();
    let ConfigError::Toml {
        line,
        column,
        message,
        ..
    } = config_error(error)
    else {
        panic!("expected a TOML error");
    };
    assert_eq!((line, column), (Some(2), Some(11)));
    assert!(message.contains("expected a boolean"), "{message}");
    assert!(!message.contains("maybe"), "{message}");
}

#[test]
fn an_invalid_winning_base_url_is_a_config_error() {
    let env = MapEnv::new().with("BAZARR_BASE_URL", "ftp://h");
    let error = config_error(Config::load_with_env(empty_config(), &env).unwrap_err());
    assert_matches!(error, ConfigError::InvalidBaseUrl { .. });
}

#[test]
fn override_key_wins_without_opening_the_env_key_file() {
    let env = MapEnv::new().with("BAZARR_API_KEY_FILE", "/nonexistent");
    let config = Config::load_with_env(overrides_with_key("cli-key"), &env).unwrap();
    assert_eq!(api_key_of(&config), "cli-key");
}

#[test]
fn env_key_wins_without_opening_the_toml_key_file() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "api_key_file = \"/nonexistent\"\n");
    let env = MapEnv::new().with("BAZARR_API_KEY", "env-key");
    let config = Config::load_with_env(overrides, &env).unwrap();
    assert_eq!(api_key_of(&config), "env-key");
}

#[test]
fn override_base_url_beats_env_and_file() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = ConfigOverrides {
        base_url: Some("https://cli.example.test".into()),
        ..file(&dir, "base_url = \"https://file.example.test\"\n")
    };
    let env = MapEnv::new().with("BAZARR_BASE_URL", "https://env.example.test");
    let config = Config::load_with_env(overrides, &env).unwrap();
    assert_eq!(config.base_url.as_str(), "https://cli.example.test/");
}

#[test]
fn env_base_url_beats_file() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "base_url = \"https://file.example.test\"\n");
    let env = MapEnv::new().with("BAZARR_BASE_URL", "https://env.example.test");
    let config = Config::load_with_env(overrides, &env).unwrap();
    assert_eq!(config.base_url.as_str(), "https://env.example.test/");
}

#[test]
fn blank_override_key_is_an_error_naming_the_flag() {
    let env = MapEnv::new().with("BAZARR_API_KEY", "env-key");
    for blank in ["", "  \t"] {
        let error = Config::load_with_env(overrides_with_key(blank), &env).unwrap_err();
        assert_eq!(
            config_error(error).to_string(),
            "the API key from --api-key is blank",
            "{blank:?}"
        );
    }
}

#[test]
fn blank_env_key_is_an_error_naming_the_variable() {
    let env = MapEnv::new().with("BAZARR_API_KEY", " ");
    let error = Config::load_with_env(empty_config(), &env).unwrap_err();
    assert_eq!(
        config_error(error).to_string(),
        "the API key from BAZARR_API_KEY is blank"
    );
}

#[test]
fn blank_toml_key_is_an_error_naming_the_field() {
    let dir = tempfile::tempdir().unwrap();
    let error =
        Config::load_with_env(file(&dir, "api_key = \"   \"\n"), &MapEnv::new()).unwrap_err();
    assert_eq!(
        config_error(error).to_string(),
        "the API key from api_key in config.toml is blank"
    );
}

#[test]
fn whitespace_only_secret_files_are_errors_naming_their_layer() {
    let dir = tempfile::tempdir().unwrap();
    let secret = dir.path().join("api-key");
    std::fs::write(&secret, " \n\t\n").unwrap();
    let secret = secret.to_str().unwrap();

    let env = MapEnv::new().with("BAZARR_API_KEY_FILE", secret);
    let error = Config::load_with_env(empty_config(), &env).unwrap_err();
    assert_eq!(
        config_error(error).to_string(),
        format!("the API key from BAZARR_API_KEY_FILE ({secret}) is blank")
    );

    // Single quotes, because a Windows path holds backslashes.
    let overrides = file(&dir, &format!("api_key_file = '{secret}'\n"));
    let file_error = Config::load_with_env(overrides, &MapEnv::new()).unwrap_err();
    assert_eq!(
        config_error(file_error).to_string(),
        "the API key from api_key_file in config.toml is blank"
    );
}

#[test]
fn env_api_key_beats_file_value() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "api_key = \"from-toml\"\n");
    let env = MapEnv::new().with("BAZARR_API_KEY", "from-env");
    let config = Config::load_with_env(overrides, &env).unwrap();
    assert_eq!(api_key_of(&config), "from-env");
}

#[test]
fn toml_value_and_file_conflict_errors() {
    let dir = tempfile::tempdir().unwrap();
    let overrides = file(&dir, "api_key = \"a\"\napi_key_file = \"/tmp/x\"\n");
    let error = config_error(Config::load_with_env(overrides, &MapEnv::new()).unwrap_err());
    assert_eq!(error, ConfigError::ConflictingApiKey);
}

#[test]
fn log_level_env_overrides_file() {
    let dir = tempfile::tempdir().unwrap();
    let text = "[log]\nlevel = \"warn\"\n";
    let from_file = Config::load_with_env(file(&dir, text), &MapEnv::new()).unwrap();
    assert_eq!(from_file.log.level.as_deref(), Some("warn"));

    let env = MapEnv::new().with("BAZARR_LOG_LEVEL", "debug");
    let from_env = Config::load_with_env(file(&dir, text), &env).unwrap();
    assert_eq!(from_env.log.level.as_deref(), Some("debug"));
}

#[test]
fn api_key_file_is_read_and_trimmed() {
    let dir = tempfile::tempdir().unwrap();
    let secret = dir.path().join("api-key");
    std::fs::write(&secret, "  secret-key\n\n").unwrap();
    let env = MapEnv::new().with("BAZARR_API_KEY_FILE", secret.to_str().unwrap());
    let config = Config::load_with_env(empty_config(), &env).unwrap();
    assert_eq!(api_key_of(&config), "secret-key");
}
