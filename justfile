[private]
default:
    @just --list

# Run the complete non-mutating repository gate
verify:
    just hygiene
    cargo fmt --all --check
    just lint
    just test
    just doc
    cargo deny check
    cargo shear

# Run fast hygiene checks without modifying files
hygiene:
    typos
    tombi format --check
    tombi lint --error-on-warnings
    ast-grep scan . .github
    ast-grep test

# Lint with strict Clippy: every feature, default features, and bazarr-core without default features
lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p bazarr-core --no-default-features --lib -- -D warnings

# Run tests and doctests with every feature, then with default features
test:
    cargo nextest run --workspace --all-targets --all-features
    cargo nextest run --workspace --all-targets
    cargo test --doc --workspace --all-features
    cargo test --doc --workspace

# Build API docs, failing on rustdoc warnings, across feature sets and private items
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --all-features
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p bazarr-core --no-default-features
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --all-features --document-private-items

# Build API docs with every feature and open them in a browser
docs-open:
    cargo doc --no-deps --workspace --all-features --open

# Format code with rustfmt
fmt:
    cargo fmt --all

# Generate an HTML coverage report from nextest runs and open it in a browser
coverage:
    cargo llvm-cov nextest --open --html

# Check public API semver compatibility of bazarr-core against its latest release
semver-check:
    cargo semver-checks check-release -p bazarr-core

# Print a static CLI completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions shell="zsh":
    cargo run --quiet -p bazarr-cli -- completions {{ shell }}

# Print a static MCP server completion script (bash|elvish|fish|nushell|powershell|zsh); redirect to install
completions-mcp shell="zsh":
    cargo run --quiet -p bazarr-mcp -- completions {{ shell }}

# Generate man pages for the CLI into <dir> (created if missing; default ./man)
man dir="man":
    cargo run --quiet -p bazarr-cli -- man {{ dir }}

# Generate man pages for the MCP server into <dir> (created if missing; default ./man)
man-mcp dir="man":
    cargo run --quiet -p bazarr-mcp -- man {{ dir }}

# Build all workspace crates in debug mode
build:
    cargo build --workspace

# Print instructions for cutting a release via release-plz
release:
    @printf '%s\n' \
        'Releases are automated by release-plz (.github/workflows/release-plz.yml):' \
        '  1. Merge conventional commits to main.' \
        '  2. Review and merge the release-plz release PR.' \
        '  3. Merging the PR publishes to crates.io, tags v<version>, creates the GitHub Release,' \
        '     builds release binaries, and updates the Homebrew tap.'

# Install both CLI and MCP server binaries locally
[parallel]
install: install-cli install-mcp

# Install the bazarr CLI binary locally
install-cli:
    cargo install --path crates/bazarr-cli --locked

# Install the bazarr-mcp server binary locally
install-mcp:
    cargo install --path crates/bazarr-mcp --locked

# Launch the MCP Inspector against bazarr-mcp
inspect *args:
    npx --yes @modelcontextprotocol/inspector cargo run -p bazarr-mcp -- {{ args }}

# Build auditable release binaries and audit them for known advisories
audit:
    cargo auditable build --release
    cargo audit bin target/release/bazarr
    cargo audit bin target/release/bazarr-mcp

# Remove build artifacts
clean:
    cargo clean
