//! Pagination envelope returned by Bazarr list endpoints.
//!
//! [`Page`] separates the records in one response from
//! the endpoint's total matching-row count, when that count is meaningful.
//! Missing `data` and `total` fields deserialize to empty and zero values.

use serde::{Deserialize, Serialize};

/// Contains records and the total count from a Bazarr paginated response.
///
/// Paginated list endpoints accept `start` and `length` query parameters, with
/// `-1` meaning all records. `total` counts the rows matching the request's
/// filters rather than the records in this page.
///
/// `total` is [`Option::None`] when the request carried an id filter that
/// makes Bazarr ignore `start` and `length` (the episode and movie wanted and
/// history lists): every matching row is in `data`, so there is no paging for
/// a total to describe. A paging footer is meaningful exactly when `total` is
/// [`Option::Some`].
///
/// # Examples
///
/// ```
/// use bazarr_core::models::Page;
///
/// let page: Page<i32> = serde_json::from_str(r#"{"data":[10,20],"total":5}"#)?;
/// assert_eq!(page.data, vec![10, 20]);
/// assert_eq!(page.total, Some(5));
///
/// let empty: Page<i32> = serde_json::from_str("{}")?;
/// assert!(empty.data.is_empty());
/// assert_eq!(empty.total, Some(0));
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
    /// Contains the filtered set's row count, not this page's length, or
    /// [`Option::None`] when an id filter made Bazarr ignore paging.
    #[serde(default = "zero_total")]
    pub total: Option<u64>,
}

/// Pages a Bazarr list request: the `start` and `length` query parameters.
///
/// Each field is sent only when set, so [`Paging::default`] sends neither and
/// Bazarr's own default applies. `start` and `length` are always written
/// first, in that order.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::Paging;
///
/// let paging = Paging { start: Some(25), length: Some(25) };
/// assert_ne!(paging, Paging::default());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paging {
    /// Skips this many rows of the filtered, sorted set.
    pub start: Option<u32>,
    /// Returns at most this many rows; Bazarr's default applies when unset.
    pub length: Option<u32>,
}

impl Paging {
    /// Appends `start` and `length`, each only when set, at the endpoint's
    /// current query position.
    pub(crate) fn write(self, query: &mut crate::wire::Query) -> &mut crate::wire::Query {
        query
            .opt_int("start", self.start)
            .opt_int("length", self.length)
    }
}

/// Supplies the `total` of a response that omits it: an empty count.
#[expect(
    clippy::unnecessary_wraps,
    reason = "serde's `default` needs a function returning the field type"
)]
const fn zero_total() -> Option<u64> {
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn page_deserializes_bazarr_envelope() {
        let json = r#"{"data":[10,20],"total":5}"#;
        let page: Page<i32> = serde_json::from_str(json).unwrap();
        assert_eq!(page.data, vec![10, 20]);
        assert_eq!(page.total, Some(5));
    }

    #[test]
    fn page_defaults_missing_fields() {
        // A marshaled response may omit an empty `data` or a zero `total`.
        let page: Page<i32> = serde_json::from_str("{}").unwrap();
        assert_eq!(page.data, [] as [i32; 0]);
        assert_eq!(page.total, Some(0));
    }

    #[test]
    fn page_serializes_an_unknown_total_as_null() {
        let page = Page::<i32> {
            data: vec![1],
            total: None,
        };
        assert_eq!(
            serde_json::to_string(&page).unwrap(),
            r#"{"data":[1],"total":null}"#
        );
    }
}
