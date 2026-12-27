# kmp-mcp

<!-- kmp:public-overview:begin -->
KMP, the Kernel Memory Protocol, is local-first memory for coding agents. It
runs beside Claude Code, Codex or Pi as one small binary with an embedded
SQLite store, and it remembers what was decided, what the evidence was and when
it happened. Never the transcript. No account, no service, no API
key: memory stays on your machine.

Ask your agent **"Why did we choose SQLite?"** and it answers from stored
evidence, or says `UNKNOWN` instead of guessing. Ask **"Show me the memory
behind this decision"** and ChronoLoom, the viewer that ships inside the
binary, opens on that decision and lights up its proof path, with time as a
dimension you can move through and a view the agent and you steer together.
Memory tools retrieve and audit the evidence, view tools steer that shared
ChronoLoom view, and the running server's `tools/list` defines the current
surface.
<!-- kmp:public-overview:end -->

- MCP Registry name: `mcp-name: io.github.underpass-ai/kmp`

```bash
cargo install kmp-mcp --locked
```

For native installation, diagnosis and the worked `kmp-mcp demo`, see the
[KMP plugin](https://github.com/underpass-ai/kmp/tree/main/plugins/kmp) for
Claude Code, Codex and Pi.

## Local by default

Run `kmp-mcp` with nothing configured and the kernel stays in this process,
the memory stays on your disk and the viewer, once asked for, binds to
loopback only. There is no
KMP account, API key or service to contact. A remote kernel is used only when
you configure one.

## Three backends

| `KMP_MCP_BACKEND` | What it talks to | What it needs |
|:--|:--|:--|
| `embedded` (default) | the kernel in this process; SQLite memory and quality telemetry | nothing; `KMP_MCP_DATA_DIR` optionally selects the directory |
| `grpc` (experimental) | a deployed kernel | `KMP_KERNEL_GRPC_ENDPOINT`, optionally the `KMP_KERNEL_GRPC_TLS_*` variables |
| `fixture` (test builds only) | the reference examples from the contract | a debug build or the `eval-hooks` feature; a release binary refuses it |

`tools/list` omits each tool's `outputSchema` by default; the answers still
carry `structuredContent`. A host that validates structured output sets
`KMP_MCP_OUTPUT_SCHEMAS=on` to have the schemas advertised (`off` or unset
omits them).

`embedded` is the one to start with: no server, no cluster, memory that
survives the session on your own disk. It also carries its own
[ChronoLoom visualizer](https://crates.io/crates/kmp-viewer) over that same
kernel — your memory as a graph, read-only and loopback only, no flag
required. A session listens on no port until the viewer is asked for: the
first `kmp_view_open` binds `http://127.0.0.1:7317/` (or a free per-session
loopback port when another session owns 7317) and the viewer stays up for the
rest of the session. The process prints a random one-session capability link
when it binds; `kmp_view_open` returns that link, and `kmp_view_get_state`
returns it once the viewer listens, when a host hides server output. The browser exchanges it for
an HttpOnly cookie and removes the token from its URL. `KMP_VIEWER_ADDR` moves
it to an explicit address; `off` declines it. `kmp_view_open` also reports
`viewer_available`, so a semantic view can never masquerade as a browser the
session did not mount.

Ask Codex or Claude to **“show me the memory behind this decision.”** The agent
can open ChronoLoom at the relevant moment, select the evidence and light up
the proof path. It declares semantic intent through `kmp_view_apply_intent`;
the browser follows by long-poll, with the move explained and undoable.

**The view is shared:** the agent can steer ChronoLoom for you; you can click,
filter, pan, undo or take control yourself at any time.

The server lists 16 tools. [What each one does](https://github.com/underpass-ai/kmp/blob/main/docs/concepts.md#the-tools),
and [how they behave in detail](https://github.com/underpass-ai/kmp/blob/main/docs/development/tool-behavior.md).

Run locally:

```bash
KMP_MCP_BACKEND=fixture cargo run -p kmp-mcp --locked
```

Install the unreleased tip instead of the published version:

```bash
cargo install --git https://github.com/underpass-ai/kmp kmp-mcp --locked
```

Building from source needs `protoc` on `PATH` (`protobuf-compiler` on
Debian/Ubuntu, `protobuf` on Homebrew).

Live gRPC backend:

```bash
KMP_KERNEL_GRPC_ENDPOINT=http://127.0.0.1:50054 cargo run -p kmp-mcp --locked
```

TLS-protected gRPC endpoint (this is not a remote MCP HTTP endpoint):

```bash
KMP_KERNEL_GRPC_ENDPOINT=https://kmp.example.com cargo run -p kmp-mcp --locked
```

For remote MCP over HTTPS, deploy the separate
[HTTP gateway](https://github.com/underpass-ai/kmp/blob/main/docs/enterprise/README.md)
and configure its authentication. The endpoint above connects this local MCP
process to a gRPC kernel.

The server reads newline-delimited JSON-RPC requests from stdin and writes
newline-delimited JSON-RPC responses to stdout. It speaks MCP `2026-07-28`,
which has no handshake, and `2025-11-25`, `2025-06-18` and `2024-11-05`, which
open with `initialize`.
Run it with nothing set and it serves the embedded kernel. An endpoint in
the environment chooses gRPC; `KMP_MCP_BACKEND=fixture` chooses the canned
responses, and has to be asked for by name so that memory which is not real
is never a default. The fixture is a test hook: it exists in debug builds
(`cargo run`, `cargo test`) and with the `eval-hooks` feature, never in a
release binary.

Minimal smoke request:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}
```

Smoke an installed binary, with the script from the repository:

```bash
KMP_MCP_BIN=kmp-mcp bash scripts/mcp/kmp-stdio-smoke.sh
```

Tool call example:

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"kmp_ask","arguments":{"about":"question:830ce83f","question":"Where did Rachel move after her recent relocation?","answer_policy":"evidence_or_unknown","budget":{"detail":"balanced","max_bytes":10000}}}}
```

When `projection.page.has_more` is true, repeat the same tool and bound
arguments with `page.cursor` set to `projection.page.next_cursor`. Only
`page.entries` and `budget.max_bytes` may change. The cursor
is opaque and remains valid while the selected response snapshot is
byte-identical; changed query/scope/detail or changed memory is rejected.

Live backend mapping:

| Tool | Kernel read/write |
|:-----|:------------------|
| `kmp_ingest` | `KernelMemoryService.Ingest` |
| `kmp_write_memory` | writer-friendly helper that validates relation quality and compiles to `KernelMemoryService.Ingest` |
| `kmp_wake` | `KernelMemoryService.Wake` |
| `kmp_ask` | `KernelMemoryService.Ask` |
| `kmp_time` | `KernelMemoryService.Goto`, `Near`, `Rewind` or `Forward`, selected by `move` |
| `kmp_relate` | `KernelMemoryService.Relate` |
| `kmp_trace` | `KernelMemoryService.Trace` |
| `kmp_inspect` | `KernelMemoryService.Inspect` |
| `kmp_condense` | `KernelMemoryService.Condense` |
| `kmp_summaries_audit` | MCP-local reading of the embedded store's event log; unavailable in live gRPC mode |
| `kmp_curate` | MCP-local; its TypeSafe opt-in lives beside the embedded store; unavailable in live gRPC mode |
| `kmp_guide` | Stateless topic lookup: a worked card and argument prose, compiled into the engine |
| `kmp_relabel` | `KernelMemoryService.Relabel` |
| ChronoLoom app data | `KernelMemoryService.ProjectVisual` (hidden from model tool discovery) |

## Language without flattening the evidence

KMP never translates or rewrites stored evidence. With a lexical-bridge table
(installed for the machine by `kmp-mcp setup`, or `<data dir>/lexical-bridge.kmpb`
for one store), `kmp_ask` reaches memory written in another language on its
own and names the word pairs that carried a citation; an answer that stands
only through a translation is medium confidence at most, and inside one
language the table only ranks and never makes an answer. A writer can attach an English rendering of a
memory as the reserved entry metadata key `summary_en`; `kmp_ask` searches it
and never cites it, the kernel lints it, and `kmp_write_memory` takes it as
`memories[].summary_en` (or attaches it to an older memory with
`search_summaries` containing `ref` and `summary_en`;
`kmp-mcp summaries pending` lists the ones that owe it). A semantic question
is asked in English with the
user's own words passed as `asked_as`; the kernel echoes them on the answer
and warns when the rendering dropped an identifier. If the English question
returns `UNKNOWN`, the agent re-asks once in the user's own words and stops.
`kmp-mcp info` says whether a store reads a bridge table.

## License

Apache-2.0.
