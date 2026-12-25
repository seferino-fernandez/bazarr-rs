use std::fmt;
use std::path::PathBuf;

/// Describes invalid or conflicting configuration.
///
/// No variant holds a configured value, because a value such as the API key
/// or a base URL with userinfo can be secret.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
///
/// # Examples
///
/// ```
/// use bazarr_core::error::ConfigError;
///
/// assert_eq!(
///     ConfigError::ConflictingApiKey.to_string(),
///     "set either api_key or api_key_file, not both"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigError {
    /// Reports a configuration file that could not be read. A default file
    /// that does not exist is not an error; one named by `--config` or
    /// `BAZARR_CONFIG` is.
    File {
        /// Names the file.
        path: PathBuf,
        /// Contains the kind of I/O failure.
        kind: std::io::ErrorKind,
    },
    /// Reports a configuration file that is not valid TOML for its settings.
    Toml {
        /// Names the file.
        path: PathBuf,
        /// Contains the one-based line of the error, when known.
        line: Option<usize>,
        /// Contains the one-based column of the error, when known.
        column: Option<usize>,
        /// Describes the problem without quoting the file or any value in it.
        message: String,
    },
    /// Reports an environment variable whose value has the wrong form.
    ///
    /// The value itself is never kept, because the variable may hold a secret.
    InvalidEnv {
        /// Names the variable.
        var: &'static str,
        /// Describes the accepted values.
        expected: &'static str,
    },
    /// Reports an API-key file that could not be read.
    SecretFile {
        /// Names the setting that named the file: `BAZARR_API_KEY_FILE` or
        /// `api_key_file`.
        source: &'static str,
        /// Names the file.
        path: PathBuf,
        /// Contains the kind of I/O failure.
        kind: std::io::ErrorKind,
    },
    /// Reports a winning API key that is empty or only whitespace.
    BlankApiKey {
        /// Names the layer that supplied the key, such as `BAZARR_API_KEY`.
        source: String,
    },
    /// Reports a configuration file that sets both `api_key` and
    /// `api_key_file`.
    ConflictingApiKey,
    /// Reports a base URL that cannot host the API.
    InvalidBaseUrl {
        /// Says what is wrong with it.
        reason: &'static str,
    },
    /// Reports an API key that cannot be sent as an HTTP header value.
    InvalidApiKeyHeader,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File { path, kind } => {
                write!(
                    f,
                    "could not read the config file {}: {kind}",
                    path.display()
                )
            }
            Self::Toml {
                path,
                line,
                column,
                message,
            } => {
                write!(f, "invalid config file {}", path.display())?;
                if let (Some(line), Some(column)) = (line, column) {
                    write!(f, " at line {line}, column {column}")?;
                }
                write!(f, ": {message}")
            }
            Self::InvalidEnv { var, expected } => write!(f, "invalid {var}: expected {expected}"),
            Self::SecretFile { source, path, kind } => write!(
                f,
                "could not read the API key file {} named by {source}: {kind}",
                path.display()
            ),
            Self::BlankApiKey { source } => write!(f, "the API key from {source} is blank"),
            Self::ConflictingApiKey => f.write_str("set either api_key or api_key_file, not both"),
            Self::InvalidBaseUrl { reason } => write!(f, "invalid base URL: {reason}"),
            Self::InvalidApiKeyHeader => f.write_str("API key contains invalid header characters"),
        }
    }
}

// `BlankApiKey::source` names a layer, not a cause, so no source is exposed.
impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}
