# Bazarr MCP server

This server exposes the Bazarr API (subtitle management for Sonarr and Radarr
libraries) as tools. Results are structured JSON. Each tool's description says
what it needs and returns.

- Ids are positive integers: Sonarr series and episode ids, Radarr movie ids,
  language-profile ids. Take them from a list or search tool; never guess one.
- A tool that serves both kinds of item takes a `media_type`: `series` or
  `movie` for library tools, `episode` or `movie` for per-item tools. The ids
  and filters of the other kind are refused.
- Lists take `page`/`page_size` (max 100) and report `total_records`. A list
  whose arguments include `verbose` returns short records; pass `verbose: true`
  for whole ones, as Bazarr sent them. The other tools refuse `verbose`.
- Bazarr accepts some writes and does them later. Their receipt says
  `queued: true`: the work is not done yet, so check the jobs list for it.
- Destructive tools (deletes, clears, subtitle syncs and mods, system tasks) may
  ask the user to confirm before they run.
- In read-only mode, write tools are hidden and refused.
- A `response_too_large` error means the result exceeded the size budget:
  narrow the request with a smaller `page_size`, a filter or a specific id.
