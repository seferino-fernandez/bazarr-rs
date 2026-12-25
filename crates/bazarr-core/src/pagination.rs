//! Pagination envelope returned by Bazarr list endpoints.
//!
//! [`Page`] separates the records in one response from
//! the endpoint's total matching-row count, when that count is meaningful.
//! Missing `data` and `total` fields deserialize to empty and zero values.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

/// Contains records and the total count from a Bazarr paginated response.
///
/// Paginated list endpoints accept `start` and `length` query parameters, with
/// `-1` meaning all records. `total` counts the rows matching the request's
/// filters rather than the records in this page.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::Page;
///
/// let page: Page<i32> = serde_json::from_str(r#"{"data":[10,20],"total":5}"#)?;
/// assert_eq!(page.data, vec![10, 20]);
/// assert_eq!(page.total, 5);
///
/// let empty: Page<i32> = serde_json::from_str("{}")?;
/// assert!(empty.data.is_empty());
/// assert_eq!(empty.total, 0);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
// The field-level `#[serde(default)]` makes the derive add a spurious
// `T: Default` bound; the real call is `Vec::<T>::default()`, which needs none.
// Pin the deserialize bound to just `DeserializeOwned` so `Call::page` stays
// free of a `Default` requirement.
#[serde(bound(deserialize = "T: serde::de::DeserializeOwned"))]
pub struct Page<T> {
    /// Contains the records returned in this response page.
    #[serde(default)]
    pub data: Vec<T>,
    /// Contains the filtered set's row count, not this page's length.
    #[serde(default)]
    pub total: u64,
}

/// Pages a Bazarr list request: the `start` and `length` query parameters.
///
/// [`Paging::default`] sends neither, and Bazarr returns every row. Bazarr
/// ignores a `start` without a positive `length`, so a start alone cannot be
/// built.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::Paging;
///
/// let second_page = Paging::window(25, 25);
/// assert_eq!((second_page.start(), second_page.length()), (25, Some(25)));
/// assert_eq!(Paging::window(25, 0), Paging::default());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paging {
    // Zero when there is no length.
    start: u32,
    length: Option<NonZeroU32>,
}

impl Paging {
    /// Skips `start` rows of the filtered, sorted set and returns at most
    /// `length` of the rest. As in Bazarr, a `length` of 0 returns every row.
    #[must_use]
    pub const fn window(start: u32, length: u32) -> Self {
        match NonZeroU32::new(length) {
            Some(length) => Self {
                start,
                length: Some(length),
            },
            None => Self {
                start: 0,
                length: None,
            },
        }
    }

    /// Returns how many rows are skipped.
    #[must_use]
    pub const fn start(self) -> u32 {
        self.start
    }

    /// Returns the most rows returned, or `None` for every row.
    #[must_use]
    pub fn length(self) -> Option<u32> {
        self.length.map(NonZeroU32::get)
    }

    /// Appends `start` and `length` at the endpoint's current query position,
    /// or nothing for every row.
    pub(crate) fn write(self, query: &mut crate::wire::Query) -> &mut crate::wire::Query {
        if let Some(length) = self.length() {
            query.int("start", self.start).int("length", length);
        }
        query
    }

    /// Returns the first row to keep and the most rows to keep, for a list
    /// paged here instead of by Bazarr.
    pub(crate) fn bounds(self) -> (usize, usize) {
        let length = self.length().map_or(usize::MAX, |length| length as usize);
        (self.start as usize, length)
    }
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn page_deserializes_bazarr_envelope() {
        let json = r#"{"data":[10,20],"total":5}"#;
        let page: Page<i32> = serde_json::from_str(json).unwrap();
        assert_eq!(page.data, vec![10, 20]);
        assert_eq!(page.total, 5);
    }

    #[test]
    fn page_defaults_missing_fields() {
        // A marshaled response may omit an empty `data` or a zero `total`.
        let page: Page<i32> = serde_json::from_str("{}").unwrap();
        assert_eq!(page.data, [] as [i32; 0]);
        assert_eq!(page.total, 0);
    }
}
