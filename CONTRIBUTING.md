# Contributing

Thanks for helping KMP remember better.

## Before You Start

KMP is local-first agent memory, but the kernel underneath it stays generic.
Start with the [architecture guide](docs/architecture/README.md) before moving
boundaries.

Non-negotiable rules:

- DDD first
- hexagonal boundaries
- no god objects
- no god files
- one main concept per file
- one use case per file
- no product-specific nouns in the kernel boundary

The public language is the one agents use: abouts, memories, evidence,
relations with their `why`, labels, the four clocks, wake, ask, time and
trace ([Concepts](docs/concepts.md)). The kernel stays free of any one
product's vocabulary: a product's own nouns (`story`, `planning.*`,
`orchestration.*`) belong in its abouts and labels, or in the integrating
product, not in a kernel type or tool.

## Toolchain

- Rust `1.97.1`
- `protoc` on `PATH` (`protobuf-compiler` on Debian and Ubuntu, `protobuf` on
  Homebrew)
- `buf`, Node and Python 3 for the full local gate
- Docker or Podman for container-backed integration tests

## Local checks

Choose checks for the documentation you changed. For public READMEs and the
plugin capability inventory:

```bash
cargo test --locked -p kmp-release --test public_readme_contract
python3 scripts/ci/kmp-capability-contract.py
```

The overview block in `plugins/kmp/README.md` is canonical; synchronize it
with `cargo run --locked --quiet -p kmp-release -- readme sync`. For installed
guide changes, follow the source, generation and behavioral checks in the
[agent surface procedure](docs/development/agent-surface.md). Do not hand-edit
generated guides or add editorial CI gates. An example under `examples/`, or
the repository's own `.kmp/memory.jsonl`, is edited through its
`requests.json` and regenerated with `bash scripts/examples/refresh.sh`;
`cargo test --locked -p kmp-mcp --test example_bundles` imports every shipped
bundle.

For Rust changes, start with:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo test --workspace --locked
```

The full local gate is `bash scripts/ci/quality-gate.sh`. It includes public
contract checks and is deliberately more expensive. The
[testing guide](docs/development/testing.md) maps embedded, container-backed
and live E2E changes to their focused gates.

## Contract Changes

If you change a public MCP, gRPC, HTTP or async contract:

- update the canonical examples under `api/examples`
- update the owning current document and executable capability contract
- keep contract tests green
- preserve generic naming
- do not introduce integrating-product nouns

Store-format and migration changes need an explicit compatibility story. A
binary must never guess which engine owns an existing store. A change to a
surface the 1.x series promises follows [Stability and support](docs/stability.md):
add, deprecate, and remove only in a major release.

## Pull Requests

Start new branches from current `origin/main` and explicitly target `main`
when opening a PR. Keep the change focused and include its validation.

Please include:

- what changed
- why it belongs in the kernel
- validation performed
- any contract or migration impact

## Documentation

Update current docs when your change affects:

- public contracts
- plugin, skill or MCP ownership
- setup, storage or privacy behavior
- enterprise deployment
- operational behavior

Keep [`docs/index.md`](docs/index.md) and
[`docs/development/README.md`](docs/development/README.md) complete. A dated
record (an increment note, an acceptance matrix, a measurement of one issue)
goes to [`docs/archive/`](docs/archive/README.md) with one index line. Historical
material remains available in Git history. Do not rewrite history
to make a new implementation look older than it is.

## Reporting Problems

Use GitHub issues for bugs and feature requests.

For security-sensitive reports, follow [`SECURITY.md`](./SECURITY.md).
