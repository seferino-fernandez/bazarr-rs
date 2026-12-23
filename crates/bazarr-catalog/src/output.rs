//! The output shape of the subtitle cue window.

use bazarr_core::models::{SubtitleCue, SubtitleCueWindow};
use serde::Serialize;

/// One window of a subtitle file's cues.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
pub struct SubtitleCuesPage {
    /// Cues in this window, in file order.
    pub cues: Vec<SubtitleCue>,
    /// 0-based offset of the first cue in this window.
    pub start: usize,
    /// Number of cues in this window.
    pub count: usize,
    /// Number of cues in the whole file.
    pub total: usize,
    /// Offset to pass as `start` for the next window; `null` once this window
    /// reaches the end of the file.
    pub next_start: Option<usize>,
}

impl SubtitleCuesPage {
    /// Builds a page for `window` starting at `start`.
    ///
    /// A `start` at or past the end yields an empty window rather than an
    /// error.
    ///
    /// # Examples
    ///
    /// ```
    /// use bazarr_catalog::SubtitleCuesPage;
    /// use bazarr_core::models::{SubtitleCue, SubtitleCueWindow};
    ///
    /// let window = SubtitleCueWindow {
    ///     cues: vec![SubtitleCue::default(), SubtitleCue::default()],
    ///     total: 5,
    /// };
    /// let page = SubtitleCuesPage::new(window, 0);
    /// assert_eq!(page.count, 2);
    /// assert_eq!(page.next_start, Some(2));
    /// ```
    pub fn new(window: SubtitleCueWindow, start: usize) -> Self {
        let SubtitleCueWindow { cues, total } = window;
        let count = cues.len();
        let end = start.saturating_add(count);
        Self {
            cues,
            start,
            count,
            total,
            next_start: (count > 0 && end < total).then_some(end),
        }
    }
}

#[cfg(test)]
mod tests {
    use bazarr_core::models::{SubtitleCue, SubtitleCueWindow};

    use super::SubtitleCuesPage;

    /// A window holding the cues numbered `first..=last` of a `total`-cue file.
    fn window(first: i64, last: i64, total: usize) -> SubtitleCueWindow {
        SubtitleCueWindow {
            cues: (first..=last)
                .map(|index| SubtitleCue {
                    index: Some(index),
                    ..SubtitleCue::default()
                })
                .collect(),
            total,
        }
    }

    #[test]
    fn a_first_window_points_at_the_next() {
        let page = SubtitleCuesPage::new(window(1, 10, 25), 0);
        assert_eq!((page.start, page.count, page.total), (0, 10, 25));
        assert_eq!(page.next_start, Some(10));
    }

    #[test]
    fn a_window_reaching_the_end_has_no_next() {
        assert_eq!(
            SubtitleCuesPage::new(window(21, 25, 25), 20).next_start,
            None
        );
        assert_eq!(
            SubtitleCuesPage::new(window(11, 20, 20), 10).next_start,
            None
        );
    }

    #[test]
    fn a_start_past_the_end_is_an_empty_window() {
        let page = SubtitleCuesPage::new(window(1, 0, 25), 30);
        assert_eq!((page.start, page.count, page.total), (30, 0, 25));
        assert_eq!(page.next_start, None);
    }
}
