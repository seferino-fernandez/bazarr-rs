//! The MCP face of an operation: the tool's arguments, how they become the
//! operation's parameters, and the shape of the tool's result.
//!
//! Every list tool pages with [`PageNumber`] and [`PageSize`] and answers
//! with one [`Items`] shape. Lists Bazarr does not page are sliced here,
//! after the call; a list whose rows have a [`Compact`] view returns that
//! view unless the caller asks for `verbose` records.

use crate::macros::plain;
use std::borrow::Cow;
use std::fmt;
use std::future::Future;

use bazarr_core::BazarrClient;
use bazarr_core::models::{Page, Paging};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{self, DeserializeOwned, Deserializer, Unexpected};
use serde::{Deserialize, Serialize, Serializer};

use crate::{Result, Run};

/// An operation the MCP server advertises as a tool.
pub trait McpOperation: Run {
    /// The tool's JSON arguments.
    type Args: DeserializeOwned + JsonSchema + Send + 'static;
    /// Tool-only input that shapes the result, such as the page to return.
    type Shape: Send;
    /// The structured tool result.
    type Result: Serialize + JsonSchema + Send + 'static;

    /// Splits the tool's arguments into the operation's parameters and the
    /// shape of its result.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Input`](crate::Failure::Input) for arguments the
    /// tool rejects before any request.
    fn params(args: Self::Args) -> Result<(Self::Params, Self::Shape)>;

    /// Shapes the operation's output into the tool result.
    fn result(output: Self::Output, shape: Self::Shape) -> Self::Result;

    /// Runs the tool: validates arguments, invokes [`Run::call`], and shapes the result.
    ///
    /// # Errors
    ///
    /// Returns the [`Failure`](crate::Failure) of
    /// [`McpOperation::params`] or of [`Run::call`].
    ///
    /// # Cancel safety
    ///
    /// Delegates to [`Run::call`]: read-only tools are cancel safe, while
    /// write tools are **not** cancel safe because Bazarr may already have
    /// applied or queued the change.
    fn handle(
        client: &BazarrClient,
        args: Self::Args,
    ) -> impl Future<Output = Result<Self::Result>> + Send {
        async move {
            let (params, shape) = Self::params(args)?;
            let output = Self::call(client, params).await?;
            Ok(Self::result(output, shape))
        }
    }
}

plain!(
    crate::ops::system::GetSystemStatus,
    crate::ops::system::PingSystem,
    crate::ops::system::GetSystemBadges,
    crate::ops::system::RunSystemTask,
    crate::ops::system::ClearSystemLogs,
    crate::ops::system::ControlSystemJob,
    crate::ops::system::EmptySystemJobQueue,
    crate::ops::system::DeleteSystemJob,
    crate::ops::system::CreateSystemBackup,
    crate::ops::system::DeleteSystemBackup,
    crate::ops::system::DismissSystemAnnouncement,
    crate::ops::system::TestSystemWebhook,
    crate::ops::library::ScanDisk,
    crate::ops::library::SearchMissing,
    crate::ops::library::SyncMetadata,
    crate::ops::library::SearchWanted,
    crate::ops::library::SetProfile,
    crate::ops::library::ClearProfile,
    crate::ops::blacklist::AddBlacklist,
    crate::ops::blacklist::DeleteBlacklist,
    crate::ops::history::GetHistoryStats,
    crate::ops::providers::GrabSubtitles,
    crate::ops::providers::ResetProviders,
    crate::ops::subtitles::SyncSubtitles,
    crate::ops::subtitles::TranslateSubtitles,
    crate::ops::subtitles::ExtractSubtitles,
    crate::ops::subtitles::ApplySubtitlesMod,
    crate::ops::subtitles::ListMediaTracks,
    crate::ops::subtitles::ListSubtitlesCues,
    crate::ops::subtitles::DownloadSubtitles,
    crate::ops::subtitles::DeleteSubtitles,
    crate::ops::subtitles::UploadSubtitles,
);

/// Most records one page of a list tool holds, so a page fits the response
/// budget.
pub const MAX_PAGE_SIZE: u32 = 100;
/// Records per page when a list tool's `page_size` is omitted.
pub const DEFAULT_PAGE_SIZE: u32 = 25;

/// Decodes an integer in `min..=max`, naming the range when it is not.
fn ranged<'de, D: Deserializer<'de>>(
    deserializer: D,
    min: u32,
    max: u32,
    expected: &'static str,
) -> std::result::Result<u32, D::Error> {
    struct Expected(&'static str);
    impl de::Expected for Expected {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }
    let value = i64::deserialize(deserializer)?;
    u32::try_from(value)
        .ok()
        .filter(|value| (min..=max).contains(value))
        .ok_or_else(|| de::Error::invalid_value(Unexpected::Signed(value), &Expected(expected)))
}

/// A one-based page number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageNumber(u32);

impl PageNumber {
    /// Returns the one-based page number.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl<'de> Deserialize<'de> for PageNumber {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        ranged(deserializer, 1, u32::MAX, "a page number of at least 1").map(Self)
    }
}

impl JsonSchema for PageNumber {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "PageNumber".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "integer", "minimum": 1, "maximum": u32::MAX, "default": 1 })
    }
}

/// How many records one page holds, from 1 to [`MAX_PAGE_SIZE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSize(u32);

impl PageSize {
    /// Returns the page size.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl<'de> Deserialize<'de> for PageSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        ranged(deserializer, 1, MAX_PAGE_SIZE, "a page size from 1 to 100").map(Self)
    }
}

impl JsonSchema for PageSize {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "PageSize".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "integer",
            "minimum": 1,
            "maximum": MAX_PAGE_SIZE,
            "default": DEFAULT_PAGE_SIZE,
        })
    }
}

/// The page a list tool returns.
///
/// # Examples
///
/// ```
/// use bazarr_catalog::mcp::{PageNumber, PageSize, Window};
/// use bazarr_core::models::Paging;
///
/// let page: PageNumber = serde_json::from_str("2")?;
/// let size: PageSize = serde_json::from_str("10")?;
/// let window = Window::new(Some(page), Some(size));
/// assert_eq!(window.paging(), Paging { start: Some(10), length: Some(10) });
///
/// let items = window.slice((1..=25).collect());
/// assert_eq!(items.items, (11..=20).collect::<Vec<_>>());
/// assert_eq!(items.total_records, Some(25));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    page: u32,
    page_size: u32,
}

impl Window {
    /// Builds a window for `page` and `page_size`, defaulting to page 1 of
    /// [`DEFAULT_PAGE_SIZE`].
    pub fn new(page: Option<PageNumber>, page_size: Option<PageSize>) -> Self {
        Self {
            page: page.map_or(1, PageNumber::get),
            page_size: page_size.map_or(DEFAULT_PAGE_SIZE, PageSize::get),
        }
    }

    /// Returns the zero-based offset of the window's first record.
    fn offset(self) -> u32 {
        self.page.saturating_sub(1).saturating_mul(self.page_size)
    }

    /// Converts the window into Bazarr's offset [`Paging`].
    pub fn paging(self) -> Paging {
        Paging {
            start: Some(self.offset()),
            length: Some(self.page_size),
        }
    }

    /// Slices the window's records out of the full list `all`.
    pub fn slice<T>(self, all: Vec<T>) -> Items<T> {
        let total = all.len();
        let items = all
            .into_iter()
            .skip(self.offset() as usize)
            .take(self.page_size as usize)
            .collect();
        self.items(items, Some(total as u64))
    }

    /// Extracts the window's records from a [`Page`] returned for [`Window::paging`].
    ///
    /// A page without a total contains every matching row because an id filter
    /// made Bazarr ignore paging, so it is sliced here instead.
    pub fn page<T>(self, page: Page<T>) -> Items<T> {
        match page.total {
            Some(total) => self.items(page.data, Some(total)),
            None => self.slice(page.data),
        }
    }

    fn items<T>(self, items: Vec<T>, total_records: Option<u64>) -> Items<T> {
        Items {
            count: items.len(),
            items,
            page: self.page,
            page_size: self.page_size,
            total_records,
        }
    }
}

/// One page of a list tool's records.
///
/// The MCP spec requires `structuredContent` to be a JSON object, so the
/// records are wrapped rather than returned as a bare array.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Items<T> {
    /// The records on this page.
    pub items: Vec<T>,
    /// The number of records on this page.
    pub count: usize,
    /// The one-based page number.
    pub page: u32,
    /// The page size asked for.
    pub page_size: u32,
    /// The number of records across all pages, when known.
    pub total_records: Option<u64>,
}

impl<T> Items<T> {
    /// Maps every record with `f`, keeping the paging metadata.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_catalog::mcp::Window;
    ///
    /// let page = Window::new(None, None).slice(vec![1, 2, 3]);
    /// let doubled = page.map(|n| n * 2);
    /// assert_eq!(doubled.items, vec![2, 4, 6]);
    /// assert_eq!(doubled.count, 3);
    /// ```
    pub fn map<U>(self, f: impl FnMut(T) -> U) -> Items<U> {
        Items {
            items: self.items.into_iter().map(f).collect(),
            count: self.count,
            page: self.page,
            page_size: self.page_size,
            total_records: self.total_records,
        }
    }

    /// Converts records into [`Compact`] views, or keeps them whole when `verbose` is `true`.
    pub fn records(self, verbose: bool) -> Items<Record<T>>
    where
        T: Compact,
    {
        self.map(|record| {
            if verbose {
                Record::Full(record)
            } else {
                Record::Compact(record.compact())
            }
        })
    }
}

/// A record type with a smaller view that list tools return by default.
///
/// The view's fields are a subset of the record's serialised fields, with
/// the same names and types, so a full record also matches the view's
/// schema.
pub trait Compact: Serialize {
    /// The compact view.
    type View: Serialize + JsonSchema;

    /// Converts this record into its compact view.
    fn compact(self) -> Self::View;
}

/// A record as its compact view, or whole.
///
/// Its schema is the compact view's: a whole record matches it too, because
/// list output schemas are left open.
#[derive(Debug, Clone, PartialEq)]
pub enum Record<T: Compact> {
    /// The compact view.
    Compact(T::View),
    /// The whole record.
    Full(T),
}

impl<T: Compact> Serialize for Record<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Compact(view) => view.serialize(serializer),
            Self::Full(record) => record.serialize(serializer),
        }
    }
}

impl<T: Compact> JsonSchema for Record<T> {
    fn inline_schema() -> bool {
        <T::View as JsonSchema>::inline_schema()
    }

    fn schema_name() -> Cow<'static, str> {
        <T::View as JsonSchema>::schema_name()
    }

    fn schema_id() -> Cow<'static, str> {
        <T::View as JsonSchema>::schema_id()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        <T::View as JsonSchema>::json_schema(generator)
    }
}

/// Arguments of a list tool that takes only paging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PageArgs {
    /// One-based page number (default 1).
    #[serde(default)]
    pub page: Option<PageNumber>,
    /// Records per page, 1 to 100 (default 25).
    #[serde(default)]
    pub page_size: Option<PageSize>,
}

impl PageArgs {
    /// Builds the [`Window`] these arguments ask for.
    pub fn window(self) -> Window {
        Window::new(self.page, self.page_size)
    }
}

/// Arguments of a list tool that takes only paging and `verbose`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListArgs {
    /// One-based page number (default 1).
    #[serde(default)]
    pub page: Option<PageNumber>,
    /// Records per page, 1 to 100 (default 25).
    #[serde(default)]
    pub page_size: Option<PageSize>,
    /// Return full records instead of compact views.
    #[serde(default)]
    pub verbose: bool,
}

impl ListArgs {
    /// Builds the [`Window`] these arguments ask for.
    pub fn window(self) -> Window {
        Window::new(self.page, self.page_size)
    }
}

#[cfg(test)]
mod tests {
    use bazarr_core::models::{Page, Paging};
    use serde_json::json;

    use super::{ListArgs, PageArgs, Window};

    fn window(page: u32, page_size: u32) -> Window {
        Window { page, page_size }
    }

    #[test]
    fn omitted_paging_is_the_first_page_of_25() {
        let args: PageArgs = serde_json::from_value(json!({})).unwrap();
        assert_eq!(
            args.window().paging(),
            Paging {
                start: Some(0),
                length: Some(25)
            }
        );
    }

    #[test]
    fn a_page_maps_to_its_offset() {
        assert_eq!(
            window(3, 10).paging(),
            Paging {
                start: Some(20),
                length: Some(10)
            }
        );
    }

    #[test]
    fn page_size_and_page_out_of_range_do_not_decode() {
        for args in [
            json!({"page_size": 0}),
            json!({"page_size": 101}),
            json!({"page_size": -1}),
            json!({"page": 0}),
        ] {
            let error = serde_json::from_value::<ListArgs>(args.clone())
                .err()
                .map(|error| error.to_string());
            assert!(
                error
                    .as_deref()
                    .is_some_and(|error| error.contains("expected a page")),
                "{args} -> {error:?}"
            );
        }
        let args: ListArgs = serde_json::from_value(json!({"page": 2, "page_size": 100})).unwrap();
        assert_eq!(args.window(), window(2, 100));
    }

    #[test]
    fn a_slice_past_the_end_is_empty_but_keeps_the_total() {
        let items = window(3, 25).slice((1..=50).collect::<Vec<u32>>());
        assert_eq!((items.count, items.total_records), (0, Some(50)));
    }

    #[test]
    fn a_page_without_a_total_is_sliced_here() {
        let page = Page {
            data: (1..=30).collect::<Vec<u32>>(),
            total: None,
        };
        let items = window(2, 25).page(page);
        assert_eq!(items.items, vec![26, 27, 28, 29, 30]);
        assert_eq!(items.total_records, Some(30));
    }

    #[test]
    fn a_page_with_a_total_is_kept_whole() {
        let page = Page {
            data: vec![1, 2],
            total: Some(40),
        };
        let items = window(2, 2).page(page);
        assert_eq!(items.items, vec![1, 2]);
        assert_eq!(items.total_records, Some(40));
    }
}
