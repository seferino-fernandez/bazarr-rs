//! Decides whether a key name is credential-like.

/// The sensitive key names, lower case, without `_` or `-`.
const SENSITIVE_KEYS: [&str; 14] = [
    "apikey",
    "apitoken",
    "token",
    "accesstoken",
    "refreshtoken",
    "password",
    "passwd",
    "passkey",
    "secret",
    "clientsecret",
    "authorization",
    "cookie",
    "setcookie",
    "xapikey",
];

/// Longer than any of the [`SENSITIVE_KEYS`], so a name that fills it cannot match.
const NAME_BUFFER: usize = 16;

/// Matches a sensitive key in any ASCII case, ignoring `_` and `-` and
/// decoding `%XY` escapes first, so `apiKey`, `api-key` and `api%5Fkey` all
/// name `apikey`.
pub(super) fn is_sensitive_key(name: &str) -> bool {
    sensitive_key(name).is_some()
}

/// Returns the normalised form of `name` when it is a sensitive key.
pub(super) fn sensitive_key(name: &str) -> Option<&'static str> {
    let mut normalized = [0_u8; NAME_BUFFER];
    let mut len = 0;
    let bytes = name.as_bytes();
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let (decoded, width) = match byte {
            b'%' => percent_decoded(bytes, index).map_or((byte, 1), |decoded| (decoded, 3)),
            _ => (byte, 1),
        };
        index = index.saturating_add(width);
        if decoded == b'_' || decoded == b'-' {
            continue;
        }
        let slot = normalized.get_mut(len)?;
        *slot = decoded.to_ascii_lowercase();
        len = len.saturating_add(1);
    }
    let normalized = normalized.get(..len)?;
    SENSITIVE_KEYS
        .into_iter()
        .find(|key| key.as_bytes() == normalized)
}

/// Decodes the `%XY` escape that starts at `index`.
fn percent_decoded(bytes: &[u8], index: usize) -> Option<u8> {
    let high = hex_value(*bytes.get(index.saturating_add(1))?)?;
    let low = hex_value(*bytes.get(index.saturating_add(2))?)?;
    Some(high.wrapping_shl(4) | low)
}

fn hex_value(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}
