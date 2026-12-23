//! Bounds the serialized size of every completed tool result.
//!
//! Results are already redacted when they are built, so finishing only
//! measures them: the whole [`CallToolResult`] as it goes on the wire,
//! `structured_content` and every content block alike, error results too.

use rmcp::model::{CallToolResult, ContentBlock};

/// A writer that only counts the bytes written to it.
///
/// It holds a count and nothing else, so measuring a value with it never
/// allocates a copy of its serialization.
#[derive(Debug, Default)]
pub(super) struct ByteCount(usize);

impl std::io::Write for ByteCount {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The text of a too-large result when the limit cannot hold even the
/// diagnostic that names the sizes.
const TOO_LARGE: &str = "response_too_large";

/// The exact compact JSON size of `value`, streamed into a [`ByteCount`];
/// `None` when it does not serialize.
pub(super) fn serialized_len(value: &impl serde::Serialize) -> Option<usize> {
    let mut count = ByteCount::default();
    serde_json::to_writer(&mut count, value).ok()?;
    Some(count.0)
}

/// Replaces a tool result whose serialization exceeds `max_bytes` with a
/// tool error telling the model how to narrow the call.
///
/// When even that error exceeds `max_bytes`, its text is the bare
/// [`TOO_LARGE`] code.
pub(super) fn enforce_response_budget(result: CallToolResult, max_bytes: usize) -> CallToolResult {
    let Some(size) = serialized_len(&result) else {
        return CallToolResult::error(vec![ContentBlock::text(
            "internal: the result could not be measured",
        )]);
    };
    if size <= max_bytes {
        return result;
    }
    let replacement = CallToolResult::error(vec![ContentBlock::text(format!(
        "{TOO_LARGE}: {size} bytes exceeds {max_bytes}; narrow the request \
         (smaller page_size, a filter, or a specific id)"
    ))]);
    if serialized_len(&replacement).is_some_and(|replaced| replaced <= max_bytes) {
        replacement
    } else {
        CallToolResult::error(vec![ContentBlock::text(TOO_LARGE)])
    }
}

#[cfg(test)]
mod tests {
    use bazarr_core::redact::Redacted;
    use rmcp::model::{CallToolResult, ContentBlock};
    use serde_json::json;
    use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
    use std::alloc::System;

    use super::{ByteCount, enforce_response_budget, serialized_len};
    use crate::tools::catalogue::tool_result;

    /// The allocator of the whole `bazarr-mcp` unit-test binary. Its counters
    /// are process-wide, so they count only one test's allocations when
    /// nextest runs each test in its own process.
    #[global_allocator]
    static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

    /// A structured result as the catalogue builds it.
    fn structured(value: &serde_json::Value) -> CallToolResult {
        tool_result(Redacted::new(value).unwrap())
    }

    /// The wire size of `result`, from an independent full serialization.
    fn wire_len(result: &CallToolResult) -> usize {
        serde_json::to_vec(result).unwrap().len()
    }

    /// Text of the result's only content block.
    fn only_text(result: &CallToolResult) -> &str {
        assert_eq!(result.content.len(), 1, "expected one content block");
        &result.content[0].as_text().expect("a text block").text
    }

    #[test]
    fn a_result_under_the_limit_passes_and_one_byte_over_is_response_too_large() {
        let success = structured(&json!({ "blob": "é\"\n".repeat(300) }));
        let error = CallToolResult::error(vec![
            ContentBlock::text("x".repeat(200)),
            ContentBlock::text("y".repeat(100)),
        ]);
        for original in [success, error] {
            let size = wire_len(&original);

            for limit in [size, size + 1] {
                assert_eq!(enforce_response_budget(original.clone(), limit), original);
            }

            let over = enforce_response_budget(original, size - 1);
            assert_eq!(over.is_error, Some(true));
            assert_eq!(over.structured_content, None);
            assert_eq!(
                only_text(&over),
                format!(
                    "response_too_large: {size} bytes exceeds {}; narrow the request \
                     (smaller page_size, a filter, or a specific id)",
                    size - 1
                )
            );
        }
    }

    /// The structured copy counts: a result whose text block alone fits the
    /// limit is still too large on the wire.
    #[test]
    fn the_budget_counts_structured_content_as_well_as_the_text() {
        let original = structured(&json!({ "blob": "x".repeat(200) }));
        let text_only = only_text(&original).len();
        let guarded = enforce_response_budget(original, text_only * 3 / 2);
        assert!(only_text(&guarded).starts_with("response_too_large: "));
    }

    #[test]
    fn a_limit_too_small_for_the_diagnostic_gets_the_bare_code() {
        let original = CallToolResult::success(vec![ContentBlock::text("x".repeat(2048))]);
        let guarded = enforce_response_budget(original, 1);
        assert_eq!(guarded.is_error, Some(true));
        assert_eq!(only_text(&guarded), "response_too_large");
    }

    #[test]
    fn the_byte_count_is_the_exact_serialized_size() {
        assert_eq!(size_of::<ByteCount>(), size_of::<usize>());
        for result in [
            CallToolResult::success(vec![ContentBlock::text("{\"ok\":true}")]),
            structured(&json!({ "blob": "é\"\n".repeat(4096) })),
            CallToolResult::error(vec![ContentBlock::text("x".repeat(512))]),
        ] {
            assert_eq!(serialized_len(&result), Some(wire_len(&result)));
        }
    }

    #[test]
    fn measuring_a_result_allocates_nothing() {
        // Skipped outside nextest's process-per-test mode: under `cargo test`
        // other tests allocate on their own threads while this one measures,
        // so the count would not be this test's.
        if std::env::var_os("NEXTEST_EXECUTION_MODE").is_none_or(|mode| mode != "process-per-test")
        {
            return;
        }
        let result = structured(&json!({
            "items": (0..2048).map(|id| json!({ "id": id, "title": "Amélie \"x\"\n" })).collect::<Vec<_>>(),
            "blob": "x".repeat(1 << 20),
        }));
        let region = Region::new(GLOBAL);
        let size = serialized_len(&result);
        let allocated = region.change();
        assert!(size.is_some_and(|size| size > 2 << 20));
        assert_eq!(
            (allocated.allocations, allocated.bytes_allocated),
            (0, 0),
            "measuring allocated"
        );
    }
}
