//! Implements two-round confirmation for destructive MCP tool calls.
//!
//! Confirmation state is sealed with a key each handler draws at random, bound to the tool
//! name and arguments, and expires after five minutes. Each state carries a random id that
//! an accepted answer spends, so a state confirms at most one call.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rmcp::model::{
    CallToolRequestParams, ElicitRequest, ElicitRequestParams, ElicitResult, ElicitationAction,
    ElicitationSchema, InputRequest, InputRequiredResult, JsonObject, ProtocolVersion,
    RequestStateCodec, SealOptions,
};
use rmcp::service::{RequestContext, ServiceError};
use rmcp::{ErrorData, RoleServer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::catalogue::Entry;
use super::pipeline::reason;
use crate::config::ConfirmDestructive;

const CONFIRM_KEY: &str = "confirm";
const SEAL_TTL: Duration = Duration::from_secs(300);

/// How many spent confirmation ids are remembered; the oldest is forgotten
/// first. A forgotten id can be replayed only until its state expires.
const CONSUMED_CAPACITY: usize = 4096;

/// A codec sealing confirmation state with a fresh random key.
pub(super) fn new_codec() -> RequestStateCodec {
    let mut key = [0_u8; RequestStateCodec::MIN_KEY_LENGTH];
    let (first, second) = key.split_at_mut(16);
    first.copy_from_slice(Uuid::new_v4().as_bytes());
    second.copy_from_slice(Uuid::new_v4().as_bytes());
    RequestStateCodec::new_unchecked(key.to_vec())
}

/// How the connected client can confirm a destructive tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ClientConfirmation {
    /// Protocol `2026-07-28+` with form elicitation: stateless two-round
    /// `input_required` / `requestState` flow.
    Stateless,
    /// Protocol `2025-06-18` up to (excluding) `2026-07-28` with form
    /// elicitation: interactive server-to-client `elicitation/create` request.
    Interactive,
    /// Client does not advertise form elicitation or speaks an older protocol.
    Unsupported,
}

/// How a call to one catalogued operation is gated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Policy {
    Run,
    ElicitStateless,
    ElicitInteractive,
    Refuse,
}

/// Decides how a call to the tool of `entry` is gated in `mode`.
pub(super) fn policy(entry: Entry, mode: ConfirmDestructive, client: ClientConfirmation) -> Policy {
    if !entry.needs_confirm {
        return Policy::Run;
    }
    match (mode, client) {
        (ConfirmDestructive::Off, _)
        | (ConfirmDestructive::Auto, ClientConfirmation::Unsupported) => Policy::Run,
        (ConfirmDestructive::Auto | ConfirmDestructive::Require, ClientConfirmation::Stateless) => {
            Policy::ElicitStateless
        }
        (
            ConfirmDestructive::Auto | ConfirmDestructive::Require,
            ClientConfirmation::Interactive,
        ) => Policy::ElicitInteractive,
        (ConfirmDestructive::Require, ClientConfirmation::Unsupported) => Policy::Refuse,
    }
}

/// The ids of the confirmations already accepted, bounded to the newest
/// [`CONSUMED_CAPACITY`].
#[derive(Debug, Default)]
pub(crate) struct ConsumedConfirmations {
    ids: HashSet<u128>,
    order: VecDeque<u128>,
}

impl ConsumedConfirmations {
    /// Spends `id`; false when it was already spent.
    fn consume(&mut self, id: u128) -> bool {
        if !self.ids.insert(id) {
            return false;
        }
        self.order.push_back(id);
        if self.order.len() > CONSUMED_CAPACITY
            && let Some(oldest) = self.order.pop_front()
        {
            self.ids.remove(&oldest);
        }
        true
    }
}

fn client_supports_form_elicitation(context: &RequestContext<RoleServer>) -> bool {
    context
        .client_capabilities()
        .and_then(|capabilities| capabilities.elicitation)
        .is_some_and(|elicitation| {
            elicitation.form.is_some() || (elicitation.form.is_none() && elicitation.url.is_none())
        })
}

pub(super) fn client_confirmation(context: &RequestContext<RoleServer>) -> ClientConfirmation {
    if !client_supports_form_elicitation(context) {
        return ClientConfirmation::Unsupported;
    }
    match context.protocol_version() {
        Some(version) if version >= ProtocolVersion::V_2026_07_28 => ClientConfirmation::Stateless,
        Some(version) if version >= ProtocolVersion::V_2025_06_18 => {
            ClientConfirmation::Interactive
        }
        _ => ClientConfirmation::Unsupported,
    }
}

/// The fingerprint of a call's arguments. Absent arguments and `{}` are the
/// same call, so they share one.
#[expect(
    clippy::indexing_slicing,
    reason = "Each masked or shifted byte is a nibble in 0..16, within the hex table"
)]
pub(super) fn args_fingerprint(arguments: Option<&JsonObject>) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let encoded = match serde_json::to_vec(arguments.unwrap_or(&JsonObject::new())) {
        Ok(encoded) => encoded,
        Err(error) => {
            tracing::error!(%error, "failed to serialize tool arguments for confirmation");
            Vec::new()
        }
    };
    let mut fingerprint = String::with_capacity(64);
    for byte in Sha256::digest(encoded) {
        fingerprint.push(char::from(HEX[usize::from(byte >> 4)]));
        fingerprint.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    fingerprint
}

/// What the user is asked before `request` runs: the operation, what it does to
/// their data, and every argument it runs with.
fn prompt(entry: Entry, request: &CallToolRequestParams) -> String {
    let mut prompt = format!("Run {} ({})?", request.name, entry.title);
    if let Some(consequence) = entry.consequence {
        prompt.push('\n');
        prompt.push_str(consequence);
    }
    let arguments: Vec<String> = entry
        .declared_keys
        .iter()
        .filter_map(|key| {
            let value = request.arguments.as_ref()?.get(*key)?;
            // `Debug` escapes line breaks and invisible characters, so a text
            // cannot pass for another line of the prompt.
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), |text| format!("{text:?}"));
            Some(format!("{key}: {value}"))
        })
        .collect();
    if !arguments.is_empty() {
        prompt.push_str("\n\n");
        prompt.push_str(&arguments.join("\n"));
    }
    prompt
}

/// Builds the form-elicitation request parameters for confirming `request`.
fn form_params(
    entry: Entry,
    request: &CallToolRequestParams,
) -> Result<ElicitRequestParams, String> {
    let requested_schema = ElicitationSchema::builder()
        .required_bool_with(CONFIRM_KEY, |schema| {
            schema
                .title("Confirm destructive operation")
                .description(format!(
                    "Confirm execution of destructive tool '{}'.",
                    request.name
                ))
        })
        .build()
        .map_err(|_message| "internal: the confirmation form could not be built".to_owned())?;
    Ok(ElicitRequestParams::FormElicitationParams {
        meta: None,
        message: prompt(entry, request),
        requested_schema,
    })
}

/// Validates a client's elicitation response, requiring `Accept` with
/// `confirm == true`.
fn check_elicitation_result(elicitation: &ElicitResult) -> Result<(), String> {
    match elicitation.action {
        ElicitationAction::Accept
            if elicitation
                .content
                .as_ref()
                .and_then(|content| content.get(CONFIRM_KEY))
                .and_then(Value::as_bool)
                == Some(true) =>
        {
            Ok(())
        }
        ElicitationAction::Accept => Err("action 'accept' did not include confirm=true".to_owned()),
        ElicitationAction::Decline => Err("action 'decline'".to_owned()),
        ElicitationAction::Cancel => Err("action 'cancel'".to_owned()),
        _ => Err("unrecognized confirmation action".to_owned()),
    }
}

/// Maps a failed interactive elicitation call to a safe decline reason.
fn interactive_error_reason(error: &ServiceError) -> String {
    if matches!(error, ServiceError::Timeout { .. }) {
        "confirmation timed out".to_owned()
    } else if matches!(error, ServiceError::Cancelled { .. }) {
        "confirmation cancelled".to_owned()
    } else {
        "elicitation request failed".to_owned()
    }
}

/// Outcome of an interactive (`2025-06-18`..`<2026-07-28`) elicitation round.
pub(super) enum InteractiveVerdict {
    Confirmed,
    Declined(String),
}

/// Prompts a legacy (`2025-06-18`..`<2026-07-28`) client via server-to-client
/// form elicitation with a [`SEAL_TTL`] timeout.
///
/// # Errors
///
/// Returns the tool error text when the confirmation form cannot be built.
pub(super) async fn elicit_interactive(
    context: &RequestContext<RoleServer>,
    entry: Entry,
    request: &CallToolRequestParams,
) -> Result<InteractiveVerdict, String> {
    let params = form_params(entry, request)?;
    match context
        .peer
        .create_elicitation_with_timeout(params, Some(SEAL_TTL))
        .await
    {
        Ok(result) => match check_elicitation_result(&result) {
            Ok(()) => Ok(InteractiveVerdict::Confirmed),
            Err(reason) => Ok(InteractiveVerdict::Declined(reason)),
        },
        Err(error) => {
            tracing::warn!(
                tool = %request.name,
                %error,
                "interactive confirmation elicitation failed"
            );
            Ok(InteractiveVerdict::Declined(interactive_error_reason(
                &error,
            )))
        }
    }
}

/// The elicitation asking the user to confirm `request`, with its sealed
/// state.
///
/// # Errors
///
/// Returns the tool error text when the form or the state cannot be built.
pub(super) fn confirmation_request(
    codec: &RequestStateCodec,
    entry: Entry,
    request: &CallToolRequestParams,
) -> Result<InputRequiredResult, String> {
    let elicitation = InputRequest::Elicitation(ElicitRequest::new(form_params(entry, request)?));
    let mut input_requests = BTreeMap::new();
    input_requests.insert(CONFIRM_KEY.to_string(), elicitation);
    let sealed = seal(codec, request, SEAL_TTL)?;
    Ok(InputRequiredResult::new(Some(input_requests), Some(sealed)))
}

/// Seals the state that confirms `request` once, until `ttl` has passed.
fn seal(
    codec: &RequestStateCodec,
    request: &CallToolRequestParams,
    ttl: Duration,
) -> Result<String, String> {
    codec
        .seal_json_with(
            &json!({
                "tool": request.name,
                "argsFingerprint": args_fingerprint(request.arguments.as_ref()),
                // JSON numbers cannot hold 128 bits, so the id travels as hex.
                "confirmationId": format!("{:032x}", Uuid::new_v4().as_u128()),
            }),
            &SealOptions::new()
                .ttl(ttl)
                .associated_data(request.name.as_bytes()),
        )
        .map_err(|_error| "internal: the confirmation state could not be sealed".to_owned())
}

#[derive(Debug)]
pub(super) enum Verdict {
    Confirmed,
    Declined(String),
    /// The state was already accepted once.
    Replayed,
}

/// Checks `request`'s answer to the confirmation sealed in `sealed`. An
/// accepted answer spends the state's id in `consumed`; a declined one
/// leaves it unspent, so it can be answered again.
pub(super) fn verify_confirmation(
    codec: &RequestStateCodec,
    consumed: &Mutex<ConsumedConfirmations>,
    sealed: &str,
    request: &CallToolRequestParams,
) -> Result<Verdict, ErrorData> {
    let payload = codec
        .open_json_with::<Value>(sealed, request.name.as_bytes())
        .map_err(|_error| {
            ErrorData::invalid_params(
                "stale or invalid confirmation state; call the tool again",
                None,
            )
        })?;
    let current_fingerprint = args_fingerprint(request.arguments.as_ref());
    if payload.get("argsFingerprint").and_then(Value::as_str) != Some(current_fingerprint.as_str())
    {
        return Err(ErrorData::invalid_params(
            "arguments changed between confirmation rounds",
            None,
        ));
    }

    let response = request
        .input_responses
        .as_ref()
        .and_then(|responses| responses.get(CONFIRM_KEY))
        .ok_or_else(|| ErrorData::invalid_params("missing confirmation response", None))?;
    let elicitation: ElicitResult = serde_json::from_value(response.clone()).map_err(|error| {
        let reason = reason(&error.to_string());
        ErrorData::invalid_params(format!("invalid confirmation response: {reason}"), None)
    })?;

    if let Err(reason) = check_elicitation_result(&elicitation) {
        return Ok(Verdict::Declined(reason));
    }

    let id = payload
        .get("confirmationId")
        .and_then(Value::as_str)
        .and_then(|id| u128::from_str_radix(id, 16).ok())
        .ok_or_else(|| {
            ErrorData::invalid_params(
                "stale or invalid confirmation state; call the tool again",
                None,
            )
        })?;
    // A panic while the lock is held cannot leave the set half
    // updated, so a poisoned lock is still sound to use.
    let mut consumed = consumed.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(if consumed.consume(id) {
        Verdict::Confirmed
    } else {
        Verdict::Replayed
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::time::Duration;

    use rmcp::model::{CallToolRequestParams, JsonObject};
    use serde_json::json;

    use super::{
        CONSUMED_CAPACITY, ConsumedConfirmations, RequestStateCodec, SealOptions, Verdict,
        args_fingerprint, confirmation_request, seal, verify_confirmation,
    };
    use crate::tools::catalogue::Entry;

    /// The entry of a destructive tool.
    const DESTRUCTIVE: Entry = Entry {
        title: "Delete it",
        consequence: Some("It is gone."),
        declared_keys: &[],
        check: |_| Ok(()),
        needs_confirm: true,
        read_only: false,
    };

    /// A codec with a fixed key, so every call seals and opens alike.
    fn codec() -> RequestStateCodec {
        RequestStateCodec::new_unchecked([7_u8; RequestStateCodec::MIN_KEY_LENGTH].to_vec())
    }

    fn request(name: &'static str, argument: i32) -> CallToolRequestParams {
        let arguments: JsonObject =
            serde_json::from_value(json!({ "episode_id": argument })).expect("object arguments");
        CallToolRequestParams::new(name).with_arguments(arguments)
    }

    fn sealed_for(request: &CallToolRequestParams) -> String {
        confirmation_request(&codec(), DESTRUCTIVE, request)
            .expect("confirmation request builds")
            .request_state
            .expect("confirmation request includes sealed state")
    }

    fn retry_with_response(
        request: &CallToolRequestParams,
        sealed: String,
        response: serde_json::Value,
    ) -> CallToolRequestParams {
        let mut input_responses = BTreeMap::new();
        input_responses.insert("confirm".to_string(), response);
        request
            .clone()
            .with_request_state(sealed)
            .with_input_responses(input_responses)
    }

    #[test]
    fn fingerprint_is_stable_lowercase_hex() {
        let arguments = request("bazarr_delete_system_job", 7).arguments;
        let fingerprint = args_fingerprint(arguments.as_ref());
        assert_eq!(fingerprint.len(), 64);
        assert!(
            fingerprint
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert_eq!(fingerprint, args_fingerprint(arguments.as_ref()));
        assert_eq!(
            fingerprint,
            "03a7066c9b4f110c321907d49869545c3330377277f5aba5c78049e670ddbac7"
        );
    }

    #[test]
    fn sealed_payload_contains_tool_fingerprint_and_a_fresh_128_bit_id() {
        let initial = request("bazarr_delete_system_job", 7);
        let open = |sealed: &str| -> serde_json::Value {
            codec()
                .open_json_with(sealed, initial.name.as_bytes())
                .expect("sealed state opens")
        };
        let payload = open(&sealed_for(&initial));
        let id = payload["confirmationId"]
            .as_str()
            .expect("the id is a string");
        assert_eq!(id.len(), 32, "{id}");
        assert!(u128::from_str_radix(id, 16).is_ok(), "{id}");
        assert_eq!(
            payload,
            json!({
                "tool": initial.name,
                "argsFingerprint": args_fingerprint(initial.arguments.as_ref()),
                "confirmationId": id,
            })
        );
        assert_ne!(open(&sealed_for(&initial))["confirmationId"], id);
    }

    #[test]
    fn an_id_is_spent_once() {
        let mut consumed = ConsumedConfirmations::default();
        assert!(consumed.consume(1));
        assert!(!consumed.consume(1));
        assert!(consumed.consume(2));
    }

    #[test]
    fn the_oldest_id_is_forgotten_past_capacity() {
        let mut consumed = ConsumedConfirmations::default();
        let accepted = u128::try_from(CONSUMED_CAPACITY).expect("capacity fits") + 1;
        for id in 0..accepted {
            assert!(consumed.consume(id), "{id}");
        }
        assert_eq!(accepted, 4097);
        assert_eq!(consumed.ids.len(), CONSUMED_CAPACITY);
        assert!(!consumed.ids.contains(&0), "the first id is forgotten");
        assert!(consumed.ids.contains(&1), "the second id is still spent");
        assert!(consumed.ids.contains(&4096), "the newest id is still spent");
    }

    #[test]
    fn an_accepted_state_is_replayed_but_a_declined_one_is_not_spent() {
        let consumed = Mutex::default();
        let initial = request("bazarr_delete_system_job", 7);
        let sealed = sealed_for(&initial);
        let decline = retry_with_response(&initial, sealed.clone(), json!({"action": "decline"}));
        let accept = retry_with_response(
            &initial,
            sealed.clone(),
            json!({"action": "accept", "content": {"confirm": true}}),
        );
        let verdict = |retry: &CallToolRequestParams| {
            verify_confirmation(&codec(), &consumed, &sealed, retry).expect("state opens")
        };
        assert_matches!(verdict(&decline), Verdict::Declined(_));
        assert_matches!(verdict(&accept), Verdict::Confirmed);
        assert_matches!(verdict(&accept), Verdict::Replayed);
    }

    #[test]
    fn seal_and_verify_accept_round_trip() {
        let arguments: JsonObject =
            serde_json::from_value(json!({ "media_type": "episode", "id": 42, "series_id": 1 }))
                .expect("object arguments");
        let initial =
            CallToolRequestParams::new("bazarr_delete_subtitles").with_arguments(arguments);
        let retry = retry_with_response(
            &initial,
            sealed_for(&initial),
            json!({"action": "accept", "content": {"confirm": true}}),
        );

        assert_matches!(
            verify_confirmation(
                &codec(),
                &Mutex::default(),
                retry.request_state.as_deref().expect("sealed state"),
                &retry
            ),
            Ok(Verdict::Confirmed)
        );
    }

    #[test]
    fn declined_action_is_declined() {
        let initial = request("bazarr_clear_system_logs", 0);
        let retry =
            retry_with_response(&initial, sealed_for(&initial), json!({"action": "decline"}));

        assert_matches!(
            verify_confirmation(
                &codec(),
                &Mutex::default(),
                retry.request_state.as_deref().expect("sealed state"),
                &retry
            ),
            Ok(Verdict::Declined(reason)) if reason.contains("decline")
        );
    }

    #[test]
    fn tampered_sealed_state_is_rejected() {
        let initial = request("bazarr_delete_system_job", 7);
        let mut sealed = sealed_for(&initial);
        sealed.push('x');
        let retry = retry_with_response(
            &initial,
            sealed.clone(),
            json!({"action": "accept", "content": {"confirm": true}}),
        );

        let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &retry).unwrap_err();
        assert_eq!(
            error.message,
            "stale or invalid confirmation state; call the tool again"
        );
    }

    #[test]
    fn state_sealed_for_another_tool_is_rejected() {
        let initial = request("bazarr_delete_system_job", 7);
        let sealed = sealed_for(&initial);
        let other = request("bazarr_control_system_job", 7);
        let retry = retry_with_response(
            &other,
            sealed.clone(),
            json!({"action": "accept", "content": {"confirm": true}}),
        );

        let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &retry).unwrap_err();
        assert_eq!(
            error.message,
            "stale or invalid confirmation state; call the tool again"
        );
    }

    #[test]
    fn changed_arguments_are_rejected() {
        let initial = request("bazarr_delete_system_job", 7);
        let sealed = sealed_for(&initial);
        let changed = request("bazarr_delete_system_job", 8);
        let retry = retry_with_response(
            &changed,
            sealed.clone(),
            json!({"action": "accept", "content": {"confirm": true}}),
        );

        let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &retry)
            .expect_err("changed arguments must be rejected");
        assert_eq!(
            error.message,
            "arguments changed between confirmation rounds"
        );
    }

    #[test]
    fn missing_fingerprint_is_rejected() {
        let initial = request("bazarr_delete_system_job", 7);
        let sealed = codec()
            .seal_json_with(
                &json!({ "tool": initial.name }),
                &SealOptions::new().associated_data(initial.name.as_bytes()),
            )
            .expect("state seals");
        let retry = retry_with_response(
            &initial,
            sealed.clone(),
            json!({"action": "accept", "content": {"confirm": true}}),
        );
        let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &retry)
            .expect_err("missing fingerprint must be rejected");
        assert_eq!(
            error.message,
            "arguments changed between confirmation rounds"
        );
    }

    #[test]
    fn an_expired_state_is_rejected() {
        let initial = request("bazarr_delete_system_job", 7);
        let ttl = Duration::from_millis(1);
        let sealed = seal(&codec(), &initial, ttl).expect("state seals");
        let retry = retry_with_response(
            &initial,
            sealed.clone(),
            json!({"action": "accept", "content": {"confirm": true}}),
        );
        // The codec reads the wall clock, which has no test double.
        std::thread::sleep(ttl * 10);

        let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &retry)
            .expect_err("an expired state must be rejected");
        assert_eq!(
            error.message,
            "stale or invalid confirmation state; call the tool again"
        );
    }

    #[test]
    fn a_missing_response_is_rejected() {
        let initial = request("bazarr_delete_system_job", 7);
        let sealed = sealed_for(&initial);
        let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &initial)
            .expect_err("a missing response must be rejected");
        assert_eq!(error.message, "missing confirmation response");
    }

    #[test]
    fn a_malformed_response_is_rejected_without_repeating_it() {
        let initial = request("bazarr_delete_system_job", 7);
        let sealed = sealed_for(&initial);
        for response in [json!({"action": "SENTINEL"}), json!("SENTINEL")] {
            let retry = retry_with_response(&initial, sealed.clone(), response);
            let error = verify_confirmation(&codec(), &Mutex::default(), &sealed, &retry)
                .expect_err("a malformed response must be rejected");
            assert!(
                error.message.starts_with("invalid confirmation response: "),
                "{}",
                error.message
            );
            assert!(!error.message.contains("SENTINEL"), "{}", error.message);
        }
    }

    #[test]
    fn false_confirmation_is_declined() {
        let initial = request("bazarr_delete_system_job", 7);
        let retry = retry_with_response(
            &initial,
            sealed_for(&initial),
            json!({"action": "accept", "content": {"confirm": false}}),
        );

        assert_matches!(
            verify_confirmation(
                &codec(),
                &Mutex::default(),
                retry.request_state.as_deref().expect("sealed state"),
                &retry
            ),
            Ok(Verdict::Declined(reason)) if reason.contains("accept")
        );
    }

    #[test]
    fn policy_matrix_covers_all_modes_and_client_capabilities() {
        use super::{ClientConfirmation as Client, Policy, policy};
        use crate::config::ConfirmDestructive as Mode;

        let safe = Entry {
            needs_confirm: false,
            ..DESTRUCTIVE
        };
        let cases = [
            (Mode::Auto, Client::Stateless, Policy::ElicitStateless),
            (Mode::Auto, Client::Interactive, Policy::ElicitInteractive),
            (Mode::Auto, Client::Unsupported, Policy::Run),
            (Mode::Require, Client::Stateless, Policy::ElicitStateless),
            (
                Mode::Require,
                Client::Interactive,
                Policy::ElicitInteractive,
            ),
            (Mode::Require, Client::Unsupported, Policy::Refuse),
            (Mode::Off, Client::Stateless, Policy::Run),
            (Mode::Off, Client::Interactive, Policy::Run),
            (Mode::Off, Client::Unsupported, Policy::Run),
        ];
        for (mode, client, expected) in cases {
            let case = format!("{mode:?}, {client:?}");
            assert_eq!(policy(safe, mode, client), Policy::Run, "{case}");
            assert_eq!(policy(DESTRUCTIVE, mode, client), expected, "{case}");
        }
    }

    #[test]
    fn interactive_error_reasons_cover_timeout_cancel_and_other() {
        use rmcp::service::ServiceError;

        use super::interactive_error_reason;

        assert_eq!(
            interactive_error_reason(&ServiceError::Timeout {
                timeout: Duration::from_secs(300)
            }),
            "confirmation timed out"
        );
        assert_eq!(
            interactive_error_reason(&ServiceError::Cancelled { reason: None }),
            "confirmation cancelled"
        );
        assert_eq!(
            interactive_error_reason(&ServiceError::TransportClosed),
            "elicitation request failed"
        );
    }
}
