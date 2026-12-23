//! Masks the user information of URLs in text.

use std::ops::Range;

use super::MASKED_VALUE;

/// Masks the user information of every `scheme://user:pass@host` URL in
/// `text`, returning `None` when there is none.
///
/// An authority ends at the first `/`, so no byte is read as part of two
/// authorities and the scan is linear.
pub(super) fn mask_user_info(text: &str) -> Option<String> {
    let mut out: Option<String> = None;
    let mut copied = 0;
    for (separator, _) in text.match_indices("://") {
        let Some(range) = user_info(text.as_bytes(), separator) else {
            continue;
        };
        if range.start < copied {
            continue;
        }
        let masked = out.get_or_insert_with(|| String::with_capacity(text.len()));
        masked.push_str(text.get(copied..range.start).unwrap_or_default());
        masked.push_str(MASKED_VALUE);
        copied = range.end;
    }
    let mut masked = out?;
    masked.push_str(text.get(copied..).unwrap_or_default());
    Some(masked)
}

/// Finds the user information of the URL whose `://` starts at `separator`.
fn user_info(bytes: &[u8], separator: usize) -> Option<Range<usize>> {
    let scheme_byte = *bytes.get(separator.checked_sub(1)?)?;
    if !scheme_byte.is_ascii_alphanumeric() {
        return None;
    }
    let start = separator.saturating_add(3);
    let authority_len = bytes
        .get(start..)?
        .iter()
        .position(|&byte| byte.is_ascii_whitespace() || b"/?#\"'<>`\\".contains(&byte))
        .unwrap_or_else(|| bytes.len().saturating_sub(start));
    let authority = bytes.get(start..start.saturating_add(authority_len))?;
    let at = authority.iter().rposition(|&byte| byte == b'@')?;
    (at > 0).then(|| start..start.saturating_add(at))
}
