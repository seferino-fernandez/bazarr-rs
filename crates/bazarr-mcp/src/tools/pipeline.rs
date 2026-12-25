//! The checks every tool call passes before it runs, in order: the
//! read-only gate, undeclared argument keys, the arguments themselves, then
//! confirmation. Each check runs before anything with an effect, so an invalid
//! call never prompts the user and a refused call never reaches Bazarr.
//!
//! Their error text names argument keys, schema paths, expected types and words
//! the schema lists, never any other submitted value, because it may be a
//! credential. An error from the call itself can name one: an upload that
//! cannot be read names its path.

use bazarr_catalog::McpOperation;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, JsonObject,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer};
use serde_json::Value;

use super::catalogue::Entry;
use super::confirm::{self, InteractiveVerdict, Policy, Verdict};
use super::handler::AppTools;

/// The serde error kinds whose message quotes the submitted value before
/// `, expected ...`.
const VALUE_QUOTING_KINDS: [&str; 5] = [
    "invalid type",
    "invalid value",
    "invalid length",
    "unknown variant",
    "unknown field",
];

impl AppTools {
    /// Checks `request` up to and including confirmation.
    ///
    /// Returns `None` when the call may run, or the response that ends it
    /// here. An unknown tool outside read-only mode passes, so the router
    /// answers it as it answers any unknown tool.
    ///
    /// # Errors
    ///
    /// Returns a protocol error for an invalid or stale confirmation state.
    pub(super) async fn admit(
        &self,
        request: &CallToolRequestParams,
        context: &RequestContext<RoleServer>,
    ) -> Result<Option<CallToolResponse>, ErrorData> {
        let entry = self.entries.get(request.name.as_ref()).copied();
        if self.settings.read_only {
            match entry {
                None => {
                    return refuse(format!(
                        "read_only: server runs in read-only mode; it serves no tool {}",
                        request.name
                    ));
                }
                Some(entry) if !entry.read_only => {
                    return refuse(format!(
                        "read_only: server runs in read-only mode; tool {} modifies bazarr",
                        request.name
                    ));
                }
                Some(_) => {}
            }
        }
        let Some(entry) = entry else {
            return Ok(None);
        };
        let empty = JsonObject::new();
        let arguments = request.arguments.as_ref().unwrap_or(&empty);
        if let Some(refusal) = undeclared_keys(arguments, entry.declared_keys) {
            return refuse(refusal);
        }
        if let Err(refusal) = (entry.check)(arguments) {
            return refuse(refusal);
        }
        match confirm::policy(
            entry,
            self.settings.confirm_destructive,
            confirm::client_confirmation(context),
        ) {
            Policy::Run => Ok(None),
            Policy::Refuse => refuse(format!(
                "confirmation_unavailable: tool {} is destructive; use an MCP client that \
                 supports form elicitation (protocol 2025-06-18+), or set \
                 confirm_destructive = \"auto\" / BAZARR_MCP_CONFIRM_DESTRUCTIVE=auto",
                request.name
            )),
            Policy::ElicitStateless => self.confirm_stateless(entry, request),
            Policy::ElicitInteractive => self.confirm_interactive(context, entry, request).await,
        }
    }

    /// Asks for a stateless (`2026-07-28+`) confirmation, or checks the answer
    /// to one.
    fn confirm_stateless(
        &self,
        entry: Entry,
        request: &CallToolRequestParams,
    ) -> Result<Option<CallToolResponse>, ErrorData> {
        let Some(sealed) = request.request_state.as_deref() else {
            return match confirm::confirmation_request(&self.codec, entry, request) {
                Ok(input_required) => Ok(Some(input_required.into())),
                Err(message) => refuse(message),
            };
        };
        match confirm::verify_confirmation(&self.codec, &self.consumed, sealed, request)? {
            Verdict::Confirmed => Ok(None),
            Verdict::Declined(reason) => refuse(format!("confirmation_declined: {reason}")),
            Verdict::Replayed => refuse(
                "confirmation_replayed: this confirmation was already used; call the tool again"
                    .to_owned(),
            ),
        }
    }

    /// Prompts a legacy (`2025-06-18`..`<2026-07-28`) client interactively and
    /// refuses unless the user accepts with `confirm = true`.
    async fn confirm_interactive(
        &self,
        context: &RequestContext<RoleServer>,
        entry: Entry,
        request: &CallToolRequestParams,
    ) -> Result<Option<CallToolResponse>, ErrorData> {
        match confirm::elicit_interactive(context, entry, request).await {
            Ok(InteractiveVerdict::Confirmed) => Ok(None),
            Ok(InteractiveVerdict::Declined(reason)) => {
                refuse(format!("confirmation_declined: {reason}"))
            }
            Err(message) => refuse(message),
        }
    }
}

/// A tool error ending the call with `message`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every exit of `admit` shares its return type"
)]
fn refuse(message: String) -> Result<Option<CallToolResponse>, ErrorData> {
    Ok(Some(
        CallToolResult::error(vec![ContentBlock::text(message)]).into(),
    ))
}

/// The refusal of the argument keys `declared` does not name, listing them
/// and the accepted ones.
fn undeclared_keys(arguments: &JsonObject, declared: &[&str]) -> Option<String> {
    let unknown: Vec<String> = arguments
        .keys()
        .filter(|key| !declared.contains(&key.as_str()))
        .map(|key| format!("`{key}`"))
        .collect();
    let noun = match unknown.len() {
        0 => return None,
        1 => "field",
        _ => "fields",
    };
    let accepted = if declared.is_empty() {
        "this tool takes no arguments".to_owned()
    } else {
        let declared: Vec<String> = declared.iter().map(|key| format!("`{key}`")).collect();
        format!("accepted: {}", declared.join(", "))
    };
    Some(format!(
        "invalid_arguments: unknown {noun} {}; {accepted}",
        unknown.join(", ")
    ))
}

/// Whether `arguments` decode into the parameters of `O` and fit together.
///
/// The router decodes them again to run the call; this pass only proves they
/// are valid before anyone is asked to confirm.
///
/// # Errors
///
/// Returns an `invalid_arguments` message naming the failing argument.
pub(super) fn check<O: McpOperation>(arguments: &JsonObject) -> Result<(), String> {
    let args = serde_path_to_error::deserialize::<_, O::Args>(Value::Object(arguments.clone()))
        .map_err(|error| {
            let reason = reason(&error.inner().to_string());
            let path = error.path().to_string();
            if path == "." {
                format!("invalid_arguments: {reason}")
            } else {
                format!("invalid_arguments: {path}: {reason}")
            }
        })?;
    O::params(args)
        .and_then(|(params, _shape)| O::check(&params))
        .map_err(|refusal| format!("invalid_arguments: {refusal}"))
}

/// `message` with any quoted submitted value dropped.
pub(super) fn reason(message: &str) -> String {
    let kind = VALUE_QUOTING_KINDS
        .into_iter()
        .find(|kind| message.starts_with(kind));
    // The last one, because the value itself can hold the same words.
    match (kind, message.rsplit_once(", expected ")) {
        (Some(kind), Some((_value, expected))) => format!("{kind}; expected {expected}"),
        (Some(kind), None) => kind.to_owned(),
        (None, _) => message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use bazarr_core::testing::InMemory;
    use rmcp::model::JsonObject;
    use serde_json::json;

    use super::reason;
    use crate::test_support::tools_over;

    #[test]
    fn a_quoted_value_is_dropped_and_the_expectation_kept() {
        for (message, expected) in [
            (
                "invalid type: string \"SENTINEL\", expected i32",
                "invalid type; expected i32",
            ),
            (
                "invalid value: integer `-1`, expected a positive id",
                "invalid value; expected a positive id",
            ),
            ("invalid length 3, expected 2", "invalid length; expected 2"),
            (
                "unknown variant `SENTINEL`, expected `ascending` or `descending`",
                "unknown variant; expected `ascending` or `descending`",
            ),
            ("missing field `id`", "missing field `id`"),
        ] {
            assert_eq!(reason(message), expected, "{message}");
        }
    }

    #[test]
    fn no_refusal_repeats_a_submitted_value() {
        let refusals: Vec<String> = tools_over(&InMemory::new())
            .entries
            .values()
            .flat_map(|entry| entry.declared_keys.iter().map(|key| (entry.check, *key)))
            .flat_map(|(check, key)| {
                [
                    json!("SENTINEL"),
                    json!("SENTINEL, expected SENTINEL"),
                    json!(["SENTINEL"]),
                    json!({ "SENTINEL": 1 }),
                ]
                .map(|value| check(&JsonObject::from_iter([(key.to_owned(), value)])))
            })
            .filter_map(Result::err)
            .collect();
        assert!(!refusals.is_empty(), "no value was refused");
        for refusal in refusals {
            assert!(!refusal.contains("SENTINEL"), "{refusal}");
        }
    }
}
