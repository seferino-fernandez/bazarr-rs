# Security policy

## Supported versions

Only the latest release of each crate (`bazarr-core`, `bazarr-catalog`,
`bazarr-cli`, `bazarr-mcp`) gets security fixes. Upgrade before reporting
if you can.

## Reporting a vulnerability

Report it privately through GitHub:
[open a private security advisory](https://github.com/seferino-fernandez/bazarr-rs/security/advisories/new).
Please don't open a public issue, discussion or pull request for it.

Include:

- the affected crate and version, and the Bazarr version if it matters;
- what an attacker can do, and the steps or input that show it;
- any fix you have in mind.

The advisory thread is where the fix is discussed and the disclosure is
coordinated. Reporters are credited in the published advisory unless they ask
not to be.

## In scope

Anything that could expose a Bazarr API key or other secret in this project's
logs, error messages or process listings, let an MCP client run a destructive
tool that read-only mode or confirmation should have blocked, or send requests
somewhere other than the configured Bazarr server.

Command output and MCP tool results carry Bazarr's data unchanged. Error
messages quote Bazarr's own text, cut when it is very long, with only the
configured API key masked. A secret that Bazarr itself returns there is out of
scope.

Vulnerabilities in Bazarr itself belong to the
[Bazarr project](https://github.com/morpheus65535/bazarr).
