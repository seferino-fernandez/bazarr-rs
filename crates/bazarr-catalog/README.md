# bazarr-catalog

Internal operation catalog shared by `bazarr-cli` and `bazarr-mcp`. This crate
is an implementation detail published to support the `bazarr-cli` and
`bazarr-mcp` binaries and is not intended as a standalone public API; use
`bazarr-core` directly for programmatic access to the Bazarr API.

Each Bazarr operation the adapters expose is declared once, as a
zero-sized type implementing `Operation`, whose `Spec` carries:

- its MCP tool name (`bazarr_<verb>_<noun>`), sentence-case title, and help;
- its safety `Policy`, one of the presets below;
- for a destructive operation, the `consequence` to state when asking for
  confirmation;
- whether Bazarr answers before it has done the work (`queued`);
- its CLI face (`cli` feature): every leaf command path that runs it, and
  any top-level shortcut with its help;
- its MCP face (`mcp` feature): the tool description.

Each operation also implements `Run`: its `Params` (`NoArgs` when it takes
none), its `Output`, a `check` that refuses `Params` that do not fit together
before anyone is asked to confirm them, and an async `call` that runs it
against a `BazarrClient`. A list returns a `Vec`, or a core `Page` when Bazarr
pages it, and a write returns a `Receipt`.

`visit` walks every operation in one list, so tests and adapters can check
both surfaces against the same set. With the `mcp` feature it also hands each
operation to `Visitor::mcp` as an `McpOperation`: the tool's arguments (which
reject unknown keys), how they become the `Params`, and the tool's result.
Every list tool except those for media tracks and subtitle cues takes `page` and
`page_size` and returns one `Items` page. When its records have a `Compact` view,
it returns that view unless the caller passes `verbose`.

## Policy presets

The presets are the only source of the MCP tool hints (`readOnlyHint`,
`destructiveHint`, `idempotentHint`, `openWorldHint`) and of the confirmation
both adapters ask for before any operation whose `destructive` is `Some(true)`.

| Preset | read only | destructive | idempotent | open world |
|---|---|---|---|---|
| `READ` | yes | | yes | |
| `SEARCH` | yes | | yes | yes |
| `CLOSED_UPDATE` | | | yes | |
| `EXTERNAL_ACTION` | | | | yes |
| `DESTRUCTIVE_UPDATE` | | yes | yes | |
| `DESTRUCTIVE_EDIT` | | yes | | |
| `DESTRUCTIVE_EXTERNAL_ACTION` | | yes | | yes |
| `DELETE` | | yes | yes | |

## Receipts

Every write returns a `Receipt` in both adapters:
`{"operation": "set_profile", "seriesIds": [1, 2], "count": 2,
"queued": false}`. `queued: true` means what was asked for has not
happened yet; each adapter points at its jobs list.

## Features

- `cli`: each operation's `CliFace`, and the `cli` module: every leaf's
  clap arguments (`CliArgs`) and how they become the operation's `Params`
  before any configuration loads. An operation split per media kind has one
  arguments type per leaf, each setting its kind.
- `mcp`: each operation's `McpFace`, `McpOperation`, and the `mcp` module:
  list paging (`PageNumber`, `PageSize`, `Window`), the `Items` page and the
  `Compact` record views, all with JSON schemas.
