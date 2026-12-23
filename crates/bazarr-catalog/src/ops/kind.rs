//! Checks for the parameters that belong to one `media_type` of a tool that
//! serves both.

use std::fmt::Display;

use crate::{Failure, Result};

/// Returns `value`, the parameter `field` that `media_type` needs.
///
/// # Errors
///
/// Returns [`Failure::Input`] naming `field` when it is missing.
pub(super) fn needs<T>(media_type: impl Display, field: &str, value: Option<T>) -> Result<T> {
    value.ok_or_else(|| {
        Failure::input(format!(
            "invalid {field}: media_type {media_type} needs {field}"
        ))
    })
}

/// Rejects `field`, a parameter of the other media type, when it was given.
///
/// # Errors
///
/// Returns [`Failure::Input`] naming `field` when `given` is true.
pub(super) fn refuses(media_type: impl Display, field: &str, given: bool) -> Result<()> {
    if given {
        Err(Failure::input(format!(
            "invalid {field}: media_type {media_type} takes no {field}"
        )))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{needs, refuses};

    #[test]
    fn a_missing_parameter_is_named_with_the_media_type_that_needs_it() {
        assert_eq!(needs("movie", "movie_id", Some(7)).ok(), Some(7));
        let error = needs::<i32>("movie", "movie_id", None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid movie_id: media_type movie needs movie_id"
        );
    }

    #[test]
    fn a_parameter_of_the_other_media_type_is_named_when_given() {
        refuses("series", "movie_ids", false).unwrap();
        let error = refuses("series", "movie_ids", true).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid movie_ids: media_type series takes no movie_ids"
        );
    }
}
