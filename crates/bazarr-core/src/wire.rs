//! Query-string parameter encoding for Bazarr endpoint methods.
//!
//! Bazarr accepts both capitalized Python booleans (`"True"` and `"False"`) and
//! lowercase booleans (`"true"` and `"false"`), depending on the endpoint. ID
//! filters repeat bracketed keys such as `seriesid[]=1&seriesid[]=2`.
//!
//! [`Query`] encodes these forms as ordered `(key, value)` pairs for a
//! [`Call`](crate::call::Call). A fixed value, such as a boolean
//! literal or an enum's wire name, is borrowed rather than copied.

use std::borrow::Cow;

/// Holds query-string pairs in wire order. A value is borrowed when it is
/// fixed text and owned when it was formatted or copied from an argument.
pub(crate) type Pairs = Vec<(&'static str, Cow<'static, str>)>;

/// Accumulates Bazarr query-string pairs in insertion order.
///
/// Methods take `&mut self` and return `&mut Self`, so a conditional param is a
/// plain inline `if`; the accumulated pairs are consumed with [`Query::build`].
#[derive(Debug, Default)]
pub(crate) struct Query {
    params: Pairs,
}

impl Query {
    /// Creates an empty query.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Appends an integer value using its decimal representation.
    pub(crate) fn int(&mut self, key: &'static str, value: impl Into<i64>) -> &mut Self {
        self.params
            .push((key, Cow::Owned(value.into().to_string())));
        self
    }

    /// Appends a string value without changing its contents.
    pub(crate) fn str(&mut self, key: &'static str, value: &str) -> &mut Self {
        self.params.push((key, Cow::Owned(value.to_owned())));
        self
    }

    /// Appends a fixed string value, such as an action or an enum's wire
    /// name, without copying it.
    pub(crate) fn fixed(&mut self, key: &'static str, value: &'static str) -> &mut Self {
        self.params.push((key, Cow::Borrowed(value)));
        self
    }

    /// Appends an integer only when a value is present.
    pub(crate) fn opt_int(
        &mut self,
        key: &'static str,
        value: Option<impl Into<i64>>,
    ) -> &mut Self {
        if let Some(value) = value {
            self.int(key, value);
        }
        self
    }

    /// Appends a string only when a value is present.
    pub(crate) fn opt_str(&mut self, key: &'static str, value: Option<&str>) -> &mut Self {
        if let Some(value) = value {
            self.str(key, value);
        }
        self
    }

    /// Appends a fixed string only when a value is present, without copying it.
    pub(crate) fn opt_fixed(
        &mut self,
        key: &'static str,
        value: Option<&'static str>,
    ) -> &mut Self {
        if let Some(value) = value {
            self.fixed(key, value);
        }
        self
    }

    /// Appends a float using its `Display` form, such as `0.5`, only when a
    /// value is present.
    pub(crate) fn opt_float(&mut self, key: &'static str, value: Option<f64>) -> &mut Self {
        if let Some(value) = value {
            self.params.push((key, Cow::Owned(value.to_string())));
        }
        self
    }

    /// Appends a capitalized Python boolean only when a value is present.
    ///
    /// Sends an explicit `"False"` for `Some(false)`, so a caller can override a
    /// server-side default rather than only enable it.
    pub(crate) fn opt_py_bool(&mut self, key: &'static str, value: Option<bool>) -> &mut Self {
        if let Some(value) = value {
            self.py_bool(key, value);
        }
        self
    }

    /// Appends a boolean as the capitalized Python literal Bazarr expects.
    ///
    /// Most write endpoints accept `"True"` or `"False"`. Subtitle-upload and
    /// blacklist `all` parameters instead use [`Query::lower_bool`].
    pub(crate) fn py_bool(&mut self, key: &'static str, value: bool) -> &mut Self {
        self.fixed(key, if value { "True" } else { "False" })
    }

    /// Appends the lowercase boolean used by uploads and blacklist selection.
    pub(crate) fn lower_bool(&mut self, key: &'static str, value: bool) -> &mut Self {
        self.fixed(key, if value { "true" } else { "false" })
    }

    /// Appends each ID as a separate value under the same key.
    ///
    /// The caller includes the `[]` suffix required by bracketed filters such
    /// as `seriesid[]=1&seriesid[]=2`.
    pub(crate) fn id_list<I: Copy + Into<i64>>(
        &mut self,
        key: &'static str,
        ids: &[I],
    ) -> &mut Self {
        for id in ids {
            self.int(key, *id);
        }
        self
    }

    /// Appends each string as a separate value under the same key.
    ///
    /// The caller includes the `[]` suffix required by repeated parameters such
    /// as `filenames[]`.
    pub(crate) fn str_list(
        &mut self,
        key: &'static str,
        values: impl IntoIterator<Item: AsRef<str>>,
    ) -> &mut Self {
        for value in values {
            self.str(key, value.as_ref());
        }
        self
    }

    /// Takes the accumulated pairs and leaves the builder empty.
    pub(crate) fn build(&mut self) -> Pairs {
        std::mem::take(&mut self.params)
    }
}

#[cfg(test)]
mod tests {
    use super::Query;
    use std::borrow::Cow;

    #[test]
    fn int_and_str_push_in_order() {
        let params = Query::new()
            .int("seriesid", 7)
            .str("language", "en")
            .build();
        assert_eq!(
            params,
            vec![("seriesid", "7".into()), ("language", "en".into()),]
        );
    }

    #[test]
    fn int_accepts_u32_and_i32() {
        let params = Query::new().int("start", 10_u32).int("id", -1_i32).build();
        assert_eq!(params[0], ("start", "10".into()));
        assert_eq!(params[1], ("id", "-1".into()));
    }

    #[test]
    fn opt_omits_none_and_includes_some() {
        let params = Query::new()
            .opt_int("start", None::<u32>)
            .opt_int("length", Some(50_u32))
            .opt_str("provider", None)
            .opt_str("language", Some("en"))
            .build();
        assert_eq!(
            params,
            vec![("length", "50".into()), ("language", "en".into()),]
        );
    }

    #[test]
    fn py_bool_capitalizes() {
        let params = Query::new()
            .py_bool("hi", true)
            .py_bool("forced", false)
            .build();
        assert_eq!(params[0], ("hi", "True".into()));
        assert_eq!(params[1], ("forced", "False".into()));
    }

    #[test]
    fn fixed_values_are_borrowed_and_argument_values_owned() {
        let params = Query::new()
            .py_bool("hi", true)
            .lower_bool("forced", false)
            .fixed("action", "sync")
            .opt_fixed("sort_order", Some("asc"))
            .opt_fixed("sort_by", None)
            .str("language", "en")
            .int("id", 7)
            .build();
        let borrowed: Vec<bool> = params
            .iter()
            .map(|(_, value)| matches!(value, Cow::Borrowed(_)))
            .collect();
        assert_eq!(borrowed, [true, true, true, true, false, false]);
        assert_eq!(
            params,
            vec![
                ("hi", "True".into()),
                ("forced", "false".into()),
                ("action", "sync".into()),
                ("sort_order", "asc".into()),
                ("language", "en".into()),
                ("id", "7".into()),
            ]
        );
    }

    #[test]
    fn opt_float_omits_none_and_displays_some() {
        let params = Query::new()
            .opt_float("quality_min_score", None)
            .opt_float("quality_min_score", Some(0.5))
            .opt_float("quality_max_framerate_deviation", Some(1.0))
            .build();
        assert_eq!(
            params,
            vec![
                ("quality_min_score", "0.5".into()),
                ("quality_max_framerate_deviation", "1".into()),
            ]
        );
    }

    #[test]
    fn opt_py_bool_omits_none_and_capitalizes_some() {
        let params = Query::new()
            .opt_py_bool("gss", None)
            .opt_py_bool("gss", Some(false))
            .opt_py_bool("no_fix_framerate", Some(true))
            .build();
        assert_eq!(
            params,
            vec![("gss", "False".into()), ("no_fix_framerate", "True".into()),]
        );
    }

    #[test]
    fn lower_bool_is_lowercase() {
        let params = Query::new()
            .lower_bool("hi", true)
            .lower_bool("forced", false)
            .build();
        assert_eq!(params[0], ("hi", "true".into()));
        assert_eq!(params[1], ("forced", "false".into()));
    }

    #[test]
    fn id_list_repeats_the_key() {
        let params = Query::new().id_list("seriesid[]", &[1, 2, 3]).build();
        assert_eq!(
            params,
            vec![
                ("seriesid[]", "1".into()),
                ("seriesid[]", "2".into()),
                ("seriesid[]", "3".into()),
            ]
        );
    }

    #[test]
    fn str_list_repeats_the_key() {
        let names = vec!["a.srt".to_string(), "b.srt".to_string()];
        let params = Query::new().str_list("filenames[]", &names).build();
        assert_eq!(
            params,
            vec![
                ("filenames[]", "a.srt".into()),
                ("filenames[]", "b.srt".into()),
            ]
        );
    }

    #[test]
    fn str_list_accepts_borrowed_strings() {
        let params = Query::new()
            .str_list("filenames[]", ["a.srt", "b.srt"])
            .build();
        assert_eq!(
            params,
            vec![
                ("filenames[]", "a.srt".into()),
                ("filenames[]", "b.srt".into()),
            ]
        );
    }

    #[test]
    fn empty_list_pushes_nothing() {
        let params = Query::new().id_list::<i32>("seriesid[]", &[]).build();
        assert_eq!(params, [] as [(&str, Cow<'_, str>); 0]);
    }
}
