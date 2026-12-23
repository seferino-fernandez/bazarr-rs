use crate::models::SubtitleFlags;
use serde::Deserialize;
use serde::Serialize;

/// Identifies one subtitle as a provider served it: the provider's name and
/// the subtitle's id within that provider.
///
/// A provider grab sends the pair as `provider` and `subtitle`, copied
/// verbatim from a [`ProviderSearchResult`]. Blacklist writes send it as
/// `provider` and `subs_id`, copied from a history or blacklist row.
/// Grouping the two keeps them from being swapped at a call site.
///
/// # Examples
///
/// ```
/// use bazarr_core::models::ProviderSubtitle;
///
/// let subtitle = ProviderSubtitle {
///     provider: "opensubtitles".to_owned(),
///     subs_id: "42".to_owned(),
/// };
/// assert_eq!(subtitle.provider, "opensubtitles");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderSubtitle {
    /// Names the provider that served the subtitle.
    pub provider: String,
    /// Identifies the subtitle within its provider.
    pub subs_id: String,
}

/// Configures how a provider grab tags and stores the subtitle.
///
/// Every field is always sent, as capitalized Python booleans.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProviderGrabOptions {
    /// Tags the grabbed subtitle as forced and/or hearing-impaired.
    pub flags: SubtitleFlags,
    /// Keeps the provider's original subtitle format.
    pub original_format: bool,
}

/// Describes one manual-search result from a subtitle provider.
///
/// Results come from `GET /api/providers/{episodes,movies}`, and every field is
/// snake case on the wire.
///
/// `forced`, `hearing_impaired`, and `original_format` are marshaled as strings
/// (e.g. `"False"`), not booleans, so they are modeled as `Option<String>`.
/// `subtitle` is an opaque long blob (base64/zlib pickle) that must be fed back
/// verbatim to the grab `POST`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProviderSearchResult {
    /// Lists release attributes that did not match the local file.
    pub dont_matches: Option<Vec<String>>,
    /// Lists release attributes that matched the local file.
    pub matches: Option<Vec<String>>,
    /// Lists release-name fragments describing the subtitle.
    pub release_info: Option<Vec<String>>,
    /// Indicates forced-subtitle status as a marshaled `"True"` or `"False"`.
    pub forced: Option<String>,
    /// Indicates hearing-impaired status as a marshaled `"True"` or `"False"`.
    pub hearing_impaired: Option<String>,
    /// Indicates original-format retention as a marshaled `"True"` or `"False"`.
    pub original_format: Option<String>,
    /// Names the subtitle language.
    pub language: Option<String>,
    /// Names the provider's uploader or author.
    pub uploader: Option<String>,
    /// Locates the subtitle on the provider.
    pub url: Option<String>,
    /// Reports the original match score before adjustments.
    pub orig_score: Option<i64>,
    /// Reports the adjusted match score used for ranking.
    pub score: Option<i64>,
    /// Reports the match score without the hash bonus.
    pub score_without_hash: Option<i64>,
    /// Names the provider and must be passed back verbatim when grabbing.
    pub provider: Option<String>,
    /// Identifies the subtitle with an opaque value passed verbatim when grabbing.
    pub subtitle: Option<String>,
}

/// Describes one provider's throttle status from `GET /api/providers`.
#[serde_with::skip_serializing_none]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ProviderStatus {
    /// Names the provider.
    pub name: Option<String>,
    /// Reports `"Good"` when the provider is healthy or its throttle status otherwise.
    pub status: Option<String>,
    /// Reports when throttling clears, or `"-"` when not throttled.
    pub retry: Option<String>,
}
