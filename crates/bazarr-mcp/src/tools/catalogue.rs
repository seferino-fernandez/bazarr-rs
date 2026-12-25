//! The MCP face of the operation catalogue: every tool, its schemas, its
//! hints and its handler come from [`bazarr_catalog::visit`].
//!
//! [`tool_result`] is the only code that turns an operation's output into a
//! tool result. Every write returns its operation's
//! [`Receipt`](bazarr_catalog::Receipt), and [`point_at_jobs`] tells the model
//! where to watch a queued one.

use std::any::TypeId;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use bazarr_catalog::{McpOperation, NoArgs, Visitor, visit};
use rmcp::ErrorData;
use rmcp::handler::server::common::{FromContextPart, schema_for_empty_input, schema_for_input};
use rmcp::handler::server::router::tool::{ToolRoute, ToolRouter};
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject, Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::error::ToolError;
use super::handler::AppTools;
use super::pipeline;
use super::schema::{close_input_schema, output_schema};

/// How `call_tool` treats one tool, computed once from its operation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Entry {
    /// The operation's title, which a confirmation prompt shows.
    pub(crate) title: &'static str,
    /// What the operation does to the user's data, if it is destructive.
    pub(crate) consequence: Option<&'static str>,
    /// The argument keys the tool's parameters accept.
    pub(crate) declared_keys: &'static [&'static str],
    /// Whether arguments are valid parameters of the operation, or why not.
    pub(crate) check: fn(&JsonObject) -> Result<(), String>,
    /// Whether the operation is destructive, so a call is confirmed first.
    pub(crate) needs_confirm: bool,
    /// Whether the operation is read-only, so read-only mode serves it.
    pub(crate) read_only: bool,
}

/// Everything the catalogue gives the handler: the router, the entry of each
/// tool by name, and every tool as advertised, sorted by name.
pub(super) struct Catalogue {
    pub(super) router: ToolRouter<AppTools>,
    pub(super) entries: HashMap<&'static str, Entry>,
    pub(super) tools: Vec<Tool>,
}

/// Builds the router, entries and advertised tools of every catalogue
/// operation the MCP server exposes.
pub(super) fn build() -> Catalogue {
    struct Routes(Catalogue);
    impl Visitor for Routes {
        fn mcp<O: McpOperation>(&mut self) {
            let tool = tool::<O>();
            let entry = Entry {
                title: O::SPEC.title,
                consequence: O::SPEC.consequence,
                declared_keys: declared_keys::<O::Args>(),
                check: pipeline::check::<O>,
                needs_confirm: O::SPEC.policy.is_destructive(),
                read_only: O::SPEC.policy.read_only,
            };
            self.0.entries.insert(O::SPEC.name, entry);
            self.0.tools.push(tool.clone());
            self.0
                .router
                .add_route(ToolRoute::new(tool, AppTools::run::<O>));
        }
    }
    let mut routes = Routes(Catalogue {
        router: ToolRouter::new(),
        entries: HashMap::new(),
        tools: Vec::new(),
    });
    visit(&mut routes);
    let mut catalogue = routes.0;
    catalogue.tools.sort_by(|a, b| a.name.cmp(&b.name));
    catalogue
}

/// The tool operation `O` is advertised as: its name, title, description,
/// closed input schema, open output schema, and all four hints from its
/// policy.
fn tool<O: McpOperation>() -> Tool {
    let spec = O::SPEC;
    let description = spec.mcp.map_or(spec.about, |face| face.description);
    let policy = spec.policy;
    let mut tool = Tool::new_with_raw(spec.name, Some(description.into()), input::<O::Args>())
        .with_title(spec.title)
        .with_raw_output_schema(output_schema::<O::Result>())
        .with_annotations(ToolAnnotations::from_raw(
            Some(spec.title.into()),
            Some(policy.read_only),
            // MCP reads an absent destructive hint as destructive, so a read
            // states `false` explicitly.
            Some(policy.is_destructive()),
            Some(policy.idempotent),
            Some(policy.open_world),
        ));
    close_input_schema(&mut tool);
    tool
}

/// The input schema of parameters `P`; an operation without parameters
/// advertises the empty object schema.
#[expect(
    clippy::expect_used,
    reason = "every catalogue parameter type is a struct, so its schema has an object root"
)]
fn input<P: JsonSchema + 'static>() -> Arc<JsonObject> {
    if TypeId::of::<P>() == TypeId::of::<NoArgs>() {
        schema_for_empty_input()
    } else {
        schema_for_input::<Parameters<P>>().expect("tool input schema has an object root")
    }
}

/// The field names `P`'s derived `Deserialize` accepts.
///
/// A derived struct deserializer hands its field list to
/// `deserialize_struct`; this deserializer records it and stops.
fn declared_keys<P: DeserializeOwned>() -> &'static [&'static str] {
    use serde::de;

    struct Fields(&'static [&'static str]);

    impl<'de> de::Deserializer<'de> for &mut Fields {
        type Error = de::value::Error;

        fn deserialize_any<V: de::Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
            Err(de::Error::custom("not a struct"))
        }

        fn deserialize_struct<V: de::Visitor<'de>>(
            self,
            _name: &'static str,
            fields: &'static [&'static str],
            _visitor: V,
        ) -> Result<V::Value, Self::Error> {
            self.0 = fields;
            Err(de::Error::custom("fields recorded"))
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit unit_struct newtype_struct seq tuple
            tuple_struct map enum identifier ignored_any
        }
    }

    let mut fields = Fields(&[]);
    drop(P::deserialize(&mut fields));
    fields.0
}

/// Builds a successful tool result from an operation's output.
///
/// The JSON moves into `structured_content` without a copy, and the one text
/// block is that JSON serialized once.
pub(super) fn tool_result(output: Value) -> CallToolResult {
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place a structured result is built"
    )]
    CallToolResult::structured(output)
}

/// Serializes `value` and builds the tool result from it.
///
/// # Errors
///
/// Returns a tool error, without the serializer's text, when `value` does
/// not serialize to JSON.
pub(super) fn output<T: Serialize>(value: &T) -> Result<CallToolResult, ToolError> {
    serde_json::to_value(value)
        .map(tool_result)
        .map_err(|_error| {
            ToolError::from("internal: the result could not be serialized".to_owned())
        })
}

type ToolFuture<'a> = Pin<Box<dyn Future<Output = Result<CallToolResult, ToolError>> + Send + 'a>>;

/// Whether a call's arguments name something by id: a movie, a profile, a job.
struct NamesAnId(bool);

impl<S> FromContextPart<ToolCallContext<'_, S>> for NamesAnId {
    fn from_context_part(context: &mut ToolCallContext<'_, S>) -> Result<Self, ErrorData> {
        let mut arguments = context.arguments.iter().flatten();
        Ok(Self(arguments.any(|(key, value)| {
            (key.ends_with("id") || key.ends_with("ids")) && !value.is_null()
        })))
    }
}

impl AppTools {
    fn run<O: McpOperation>(
        &self,
        NamesAnId(names_an_id): NamesAnId,
        Parameters(args): Parameters<O::Args>,
    ) -> ToolFuture<'_> {
        Box::pin(async move {
            let result = O::handle(&self.client, args)
                .await
                .map_err(|failure| ToolError::of_call(failure, names_an_id))?;
            output(&result)
        })
    }
}

/// Tells the model where to follow a queued operation. It promises no job:
/// some tasks never show in the list, and one already running is skipped.
const JOBS_HINT: &str = "Bazarr accepted this but has not done it yet; `bazarr_list_system_jobs` shows the jobs it has queued, is running and has finished.";

/// Appends [`JOBS_HINT`] as a second text block to a receipt whose `queued`
/// is `true`, leaving the structured receipt itself unchanged.
pub(super) fn point_at_jobs(mut result: CallToolResult) -> CallToolResult {
    let queued = result
        .structured_content
        .as_ref()
        .and_then(|value| value.get("queued"))
        .and_then(Value::as_bool)
        == Some(true);
    if queued && result.is_error != Some(true) {
        result.content.push(ContentBlock::text(JOBS_HINT));
    }
    result
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use bazarr_catalog::{McpOperation, Receipt, ReceiptIds, Spec, Visitor, ops, visit};
    use bazarr_core::testing::InMemory;
    use rmcp::model::{CallToolResult, Tool};
    use serde_json::{Value, json};

    use super::{JOBS_HINT, output, point_at_jobs, tool_result};
    use crate::test_support::{ToolHarness, tools_over};
    use crate::tools::handler::AppTools;

    fn tools() -> AppTools {
        tools_over(&InMemory::new())
    }

    /// Every operation the server exposes, by tool name.
    fn mcp_specs() -> Vec<Spec> {
        struct Specs(Vec<Spec>);
        impl Visitor for Specs {
            fn mcp<O: McpOperation>(&mut self) {
                self.0.push(O::SPEC);
            }
        }
        let mut specs = Specs(Vec::new());
        visit(&mut specs);
        specs.0
    }

    /// The advertised tool named `name`.
    fn advertised(tools: &AppTools, name: &str) -> Tool {
        tools
            .all_tools
            .iter()
            .find(|tool| tool.name == name)
            .unwrap_or_else(|| panic!("tool {name} is advertised"))
            .clone()
    }

    /// The largest input schema a tool may advertise, in bytes.
    const MAX_INPUT_SCHEMA_BYTES: usize = 4096;
    /// The largest output schema a tool may advertise, in bytes.
    const MAX_OUTPUT_SCHEMA_BYTES: usize = 8192;

    #[test]
    #[expect(
        clippy::print_stdout,
        reason = "the largest schemas are printed so a regression is easy to see"
    )]
    fn every_tool_schema_fits_the_size_caps() {
        let tools = tools();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        for tool in tools.all_tools.iter() {
            let input = serde_json::to_vec(tool.input_schema.as_ref())
                .unwrap()
                .len();
            let output = tool.output_schema.as_ref().map_or(0, |schema| {
                serde_json::to_vec(schema.as_ref()).unwrap().len()
            });
            inputs.push((input, tool.name.to_string()));
            outputs.push((output, tool.name.to_string()));
        }
        inputs.sort_unstable_by(|a, b| b.cmp(a));
        outputs.sort_unstable_by(|a, b| b.cmp(a));
        println!("largest input schemas (cap {MAX_INPUT_SCHEMA_BYTES} bytes):");
        for (bytes, name) in &inputs[..3] {
            println!("  {bytes:>5} {name}");
        }
        println!("largest output schemas (cap {MAX_OUTPUT_SCHEMA_BYTES} bytes):");
        for (bytes, name) in &outputs[..3] {
            println!("  {bytes:>5} {name}");
        }
        let over: Vec<_> = inputs
            .iter()
            .filter(|(bytes, _)| *bytes > MAX_INPUT_SCHEMA_BYTES)
            .chain(
                outputs
                    .iter()
                    .filter(|(bytes, _)| *bytes > MAX_OUTPUT_SCHEMA_BYTES),
            )
            .collect();
        assert!(over.is_empty(), "schemas over their cap: {over:?}");
    }

    #[tokio::test]
    async fn a_not_found_points_at_the_list_tools_only_when_the_call_names_an_id() {
        // The in-memory Bazarr answers every route it was not told about with 404.
        let harness = ToolHarness::start();
        let hint = "use the matching list tool to find valid ids";
        let subtitle = json!({ "media_type": "movie", "id": 7, "language": "en" });
        for (tool, arguments, names_an_id) in [
            ("bazarr_get_system_ping", json!({}), false),
            (
                "bazarr_list_library",
                json!({ "media_type": "movie" }),
                false,
            ),
            ("bazarr_download_subtitles", subtitle, true),
            ("bazarr_run_system_task", json!({ "taskid": "gone" }), true),
        ] {
            let error = harness.call(tool, arguments).await.error_text();
            assert!(error.contains("HTTP 404"), "{tool}: {error}");
            assert_eq!(error.contains(hint), names_an_id, "{tool}: {error}");
        }
    }

    #[test]
    fn every_advertised_tool_has_the_title_of_its_annotations() {
        for tool in tools().all_tools.iter() {
            let annotations = tool.annotations.as_ref().expect("annotations");
            assert!(
                tool.title.as_deref().is_some_and(|title| !title.is_empty()),
                "{} has no title",
                tool.name
            );
            assert_eq!(tool.title, annotations.title, "{}", tool.name);
        }
    }

    #[test]
    fn entries_have_one_row_per_operation_with_its_param_schema_keys() {
        let tools = tools();
        let names: BTreeSet<&str> = mcp_specs().iter().map(|spec| spec.name).collect();
        let rows: BTreeSet<&str> = tools.entries.keys().copied().collect();
        assert_eq!(rows, names);
        assert_eq!(tools.entries.len(), mcp_specs().len());
        for (name, entry) in &tools.entries {
            let tool = advertised(&tools, name);
            let properties: BTreeSet<&str> = tool.input_schema["properties"]
                .as_object()
                .unwrap_or_else(|| panic!("{name} declares properties"))
                .keys()
                .map(String::as_str)
                .collect();
            let declared: BTreeSet<&str> = entry.declared_keys.iter().copied().collect();
            assert_eq!(declared, properties, "declared keys of {name}");
            assert_eq!(
                declared.len(),
                entry.declared_keys.len(),
                "{name} declares a key twice"
            );
        }
    }

    #[test]
    fn entries_take_confirmation_and_read_only_from_the_policy() {
        let tools = tools();
        for spec in mcp_specs() {
            let entry = tools.entries[spec.name];
            assert_eq!(
                entry.needs_confirm,
                spec.policy.is_destructive(),
                "{}",
                spec.name
            );
            assert_eq!(entry.read_only, spec.policy.read_only, "{}", spec.name);
        }
    }

    #[test]
    fn routed_tools_are_the_catalogue_tools() {
        let routed: BTreeSet<String> = tools()
            .router
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect();
        let catalogue: BTreeSet<String> = mcp_specs()
            .iter()
            .map(|spec| spec.name.to_owned())
            .collect();
        assert_eq!(routed, catalogue);
    }

    #[test]
    fn routes_carry_the_advertised_tools() {
        let tools = tools();
        let mut routed = tools.router.list_all();
        routed.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(routed.as_slice(), &*tools.all_tools);
    }

    #[test]
    fn read_only_tools_are_the_read_only_entries() {
        let tools = tools();
        let listed: Vec<&str> = tools
            .read_only_tools
            .iter()
            .map(|tool| tool.name.as_ref())
            .collect();
        let expected: Vec<&str> = tools
            .all_tools
            .iter()
            .map(|tool| tool.name.as_ref())
            .filter(|name| tools.entries[name].read_only)
            .collect();
        assert!(!expected.is_empty() && expected.len() < tools.all_tools.len());
        assert_eq!(listed, expected);
    }

    #[test]
    fn every_advertised_tool_has_four_hints_from_its_preset() {
        let tools = tools();
        for spec in mcp_specs() {
            let tool = advertised(&tools, spec.name);
            let annotations = tool.annotations.expect("annotations");
            assert_eq!(
                (
                    annotations.read_only_hint,
                    annotations.destructive_hint,
                    annotations.idempotent_hint,
                    annotations.open_world_hint,
                ),
                (
                    Some(spec.policy.read_only),
                    Some(spec.policy.destructive == Some(true)),
                    Some(spec.policy.idempotent),
                    Some(spec.policy.open_world),
                ),
                "hints of {}",
                spec.name
            );
        }
    }

    /// The tools that need confirmation, by name: a second declaration that
    /// catches a tool mapped to the wrong operation, which every other test
    /// would accept because it reads the same catalogue.
    const DESTRUCTIVE_TOOLS: [&str; 11] = [
        "bazarr_add_blacklist",
        "bazarr_apply_subtitles_mod",
        "bazarr_clear_profile",
        "bazarr_clear_system_logs",
        "bazarr_delete_blacklist",
        "bazarr_delete_subtitles",
        "bazarr_delete_system_backup",
        "bazarr_delete_system_job",
        "bazarr_empty_system_job_queue",
        "bazarr_run_system_task",
        "bazarr_sync_subtitles",
    ];

    #[test]
    fn served_destructive_hints_match_the_hand_written_tool_set() {
        let served: BTreeSet<String> = tools()
            .all_tools
            .iter()
            .filter(|tool| {
                tool.annotations
                    .as_ref()
                    .and_then(|annotations| annotations.destructive_hint)
                    == Some(true)
            })
            .map(|tool| tool.name.to_string())
            .collect();
        let expected: BTreeSet<String> = DESTRUCTIVE_TOOLS
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(served, expected);
    }

    /// Resolves the local `$ref` at `node` against `root`, if it is one.
    fn resolved<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
        node["$ref"]
            .as_str()
            .and_then(|reference| reference.strip_prefix('#'))
            .and_then(|pointer| root.pointer(pointer))
            .unwrap_or(node)
    }

    #[test]
    fn list_library_sort_by_offers_each_kinds_columns() {
        let schema = advertised(&tools(), "bazarr_list_library").input_schema;
        let schema = Value::Object((*schema).clone());
        let sort_by = &schema["properties"]["sort_by"]["anyOf"][0];
        let columns: Vec<Vec<&str>> = resolved(&schema, sort_by)["anyOf"]
            .as_array()
            .expect("sort_by is one enum per kind")
            .iter()
            .map(|branch| {
                branch["enum"]
                    .as_array()
                    .expect("each kind's columns are an enum")
                    .iter()
                    .filter_map(Value::as_str)
                    .collect()
            })
            .collect();
        assert_eq!(
            columns,
            [
                vec![
                    "title",
                    "year",
                    "episodeFileCount",
                    "episodeMissingCount",
                    "profileId",
                    "createdAtTimestamp"
                ],
                vec![
                    "title",
                    "year",
                    "profileId",
                    "audio_language",
                    "createdAtTimestamp"
                ],
            ]
        );
    }

    #[test]
    fn every_id_argument_is_declared_a_positive_integer() {
        let mut checked = 0;
        for tool in tools().all_tools.iter() {
            for id in ["id", "series_id", "episode_id", "movie_id", "profile_id"] {
                if let Some(property) = tool.input_schema["properties"].get(id) {
                    assert_eq!(property["minimum"], 1, "{} {id}: {property}", tool.name);
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "no tool takes an id");
    }

    #[test]
    fn the_id_filters_of_the_list_tools_need_at_least_one_id() {
        let tools = tools();
        for (name, filters) in [
            ("bazarr_list_library", ["series_ids", "movie_ids"]),
            ("bazarr_list_wanted", ["episode_ids", "movie_ids"]),
            ("bazarr_list_episodes", ["series_ids", "episode_ids"]),
        ] {
            let schema = advertised(&tools, name).input_schema;
            for ids in filters {
                assert_eq!(schema["properties"][ids]["minItems"], 1, "{name} {ids}");
            }
        }
    }

    #[test]
    fn profile_tools_require_the_media_type_and_take_either_kinds_ids() {
        let tools = tools();
        for (name, takes_profile) in [
            ("bazarr_set_profile", true),
            ("bazarr_clear_profile", false),
        ] {
            let schema = advertised(&tools, name).input_schema;
            let mut required = vec!["media_type"];
            if takes_profile {
                required.push("profile_id");
                assert_eq!(schema["properties"]["profile_id"]["type"], "integer");
            } else {
                assert!(schema["properties"].get("profile_id").is_none(), "{name}");
            }
            assert_eq!(schema["required"], json!(required), "{name}");
            for ids in ["series_ids", "movie_ids"] {
                assert_eq!(schema["properties"][ids]["minItems"], 1, "{name} {ids}");
            }
        }
    }

    /// The tools whose output is tagged by `media_type`, with each kind's
    /// tag.
    const TAGGED_OUTPUTS: [(&str, [&str; 2]); 4] = [
        ("bazarr_list_library", ["series", "movie"]),
        ("bazarr_list_wanted", ["episode", "movie"]),
        ("bazarr_list_history", ["episode", "movie"]),
        ("bazarr_list_blacklist", ["episode", "movie"]),
    ];

    /// Each branch carries the page's fields next to the tag, and stays open
    /// so a verbose page of whole records matches it.
    #[test]
    fn tagged_outputs_are_an_object_typed_one_of_with_one_open_page_branch_per_kind() {
        let tools = tools();
        for (name, tags) in TAGGED_OUTPUTS {
            let tool = advertised(&tools, name);
            let schema = tool.output_schema.expect("an output schema");
            assert_eq!(schema["type"], "object", "{name}");
            assert!(schema.get("additionalProperties").is_none(), "{name}");
            let branches = schema["oneOf"].as_array().expect("a oneOf");
            assert_eq!(branches.len(), 2, "{name}");
            for (branch, tag) in branches.iter().zip(tags) {
                assert!(branch.get("$ref").is_none(), "{name} {tag}");
                assert!(branch.get("additionalProperties").is_none(), "{name} {tag}");
                assert_eq!(branch["properties"]["media_type"]["const"], tag, "{name}");
                for field in ["items", "count", "page", "page_size", "total_records"] {
                    assert!(
                        branch["properties"].get(field).is_some(),
                        "{name} {tag} lacks {field}"
                    );
                }
            }
        }
    }

    #[test]
    fn optional_only_tools_require_nothing() {
        let tools = tools();
        for name in [
            "bazarr_list_providers",
            "bazarr_list_languages",
            "bazarr_get_history_stats",
        ] {
            assert_eq!(
                advertised(&tools, name).input_schema["required"],
                json!([]),
                "{name}"
            );
        }
    }

    #[test]
    fn sync_quality_ratios_advertise_unit_bounds() {
        let tool = advertised(&tools(), "bazarr_sync_subtitles");
        for field in ["quality_min_score", "quality_max_framerate_deviation"] {
            let property = &tool.input_schema["properties"][field];
            assert_eq!(property["minimum"], json!(0.0), "{field}");
            assert_eq!(property["maximum"], json!(1.0), "{field}");
        }
    }

    /// Strict MCP clients validate results against `outputSchema`, so a closed
    /// status enum would reject a status Bazarr adds later.
    #[test]
    fn system_jobs_output_status_accepts_unknown_strings_and_lists_known_values() {
        fn resolve<'a>(root: &'a Value, mut node: &'a Value) -> &'a Value {
            while let Some(reference) = node["$ref"].as_str() {
                let pointer = reference
                    .strip_prefix('#')
                    .expect("schema references are local JSON pointers");
                node = root.pointer(pointer).expect("schema reference resolves");
            }
            node
        }

        fn branches<'a>(root: &'a Value, node: &'a Value) -> Vec<&'a Value> {
            let node = resolve(root, node);
            if let Some(options) = node["anyOf"]
                .as_array()
                .or_else(|| node["oneOf"].as_array())
            {
                options
                    .iter()
                    .flat_map(|option| branches(root, option))
                    .collect()
            } else {
                vec![node]
            }
        }

        let tool = advertised(&tools(), "bazarr_list_system_jobs");
        let schema = serde_json::to_value(
            tool.output_schema
                .as_ref()
                .expect("jobs have an output schema"),
        )
        .expect("output schema serializes");
        let root = resolve(&schema, &schema);
        let items = resolve(&schema, &root["properties"]["items"]);
        let row = resolve(&schema, &items["items"]);
        let status = row["properties"]
            .get("status")
            .expect("job rows advertise a status property");
        let branches = branches(&schema, status);

        assert!(
            branches.iter().any(|branch| {
                branch["type"] == "string"
                    && branch.get("enum").is_none()
                    && branch.get("const").is_none()
            }),
            "job status output schema must accept arbitrary strings, including unknown statuses"
        );
        for known in ["pending", "running", "failed", "completed"] {
            assert!(
                branches.iter().any(|branch| {
                    branch["const"] == known
                        || branch["enum"]
                            .as_array()
                            .is_some_and(|values| values.iter().any(|value| value == known))
                }),
                "job status output schema must still list known value {known}"
            );
        }
    }

    /// The text blocks of `result`, in order.
    fn texts(result: &CallToolResult) -> Vec<String> {
        result
            .content
            .iter()
            .filter_map(|block| block.as_text().map(|text| text.text.clone()))
            .collect()
    }

    /// The tool result a receipt finishes into.
    fn finished(receipt: &Receipt) -> CallToolResult {
        output(receipt).unwrap()
    }

    /// The address of the heap buffer of the string under `key`.
    fn buffer(value: &Value, key: &str) -> *const u8 {
        value[key].as_str().expect("string member").as_ptr()
    }

    #[test]
    fn a_tool_result_moves_the_value_and_serializes_its_text_once() {
        let value = json!({ "blob": "x".repeat(4096) });
        let before = buffer(&value, "blob");

        let result = tool_result(value);

        let structured = result.structured_content.as_ref().expect("structured");
        // The same allocation: the value was moved into the result, not cloned.
        assert_eq!(buffer(structured, "blob"), before);
        assert_eq!(texts(&result), [serde_json::to_string(structured).unwrap()]);
        assert_eq!(result.is_error, Some(false));
    }

    #[test]
    fn an_output_that_does_not_serialize_is_a_tool_error_without_serde_text() {
        /// A value whose `Serialize` always fails.
        struct Unserializable;

        impl serde::Serialize for Unserializable {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("refused at line 7"))
            }
        }

        let error = output(&Unserializable).unwrap_err();
        let text = error.to_string();
        assert!(!text.contains("refused"), "serde text leaked: {text}");
        assert!(text.starts_with("internal: "), "got: {text}");
        let result = CallToolResult::error(rmcp::model::IntoContents::into_contents(error));
        assert_eq!(result.is_error, Some(true));
    }

    #[test]
    fn a_queued_receipt_points_at_the_jobs_list() {
        let queued = Receipt::new::<ops::system::CreateSystemBackup>(ReceiptIds::None);
        let result = point_at_jobs(finished(&queued));
        assert_eq!(
            result.structured_content,
            Some(json!({
                "operation": "create_system_backup",
                "count": 0,
                "queued": true,
            }))
        );
        assert_eq!(texts(&result).last().map(String::as_str), Some(JOBS_HINT));
    }

    #[test]
    fn a_receipt_that_is_not_queued_gets_no_hint() {
        let done = Receipt::new::<ops::system::ClearSystemLogs>(ReceiptIds::None);
        let result = point_at_jobs(finished(&done));
        assert_eq!(texts(&result).len(), 1);
        assert!(!texts(&result).contains(&JOBS_HINT.to_owned()));
    }
}
