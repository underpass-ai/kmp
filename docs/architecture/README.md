# Architecture

This section is technical by design. It describes the executable boundaries
shared by the embedded and enterprise compositions.

The 1.0 compatibility promise covers the local path only: the MCP tools over
stdio, the CLI, the store format, export/import and the viewer. MCP over
HTTP, the gRPC API (`v1beta1`), the non-embedded adapters (Valkey, NATS,
Neo4j) with `kmp-server`, and semantic retrieval are experimental and outside
that promise.

Pages in this section:

- [ChronoLoom layer map](chronoloom-layer-map.md): the layers of the viewer's
  view aggregate and browser application, as the #463 refactor laid them out.
- [ChronoLoom shared scene](chronoloom-shared-scene.md): about planes, the
  human handoff and the renderer boundaries.
- [Authored card history](authored-card-history.md): how `kmp_condense` cards
  are stored, exported and read at a past instant.
- `kmp-mcp-conformance.tsv`: the input of `scripts/ci/kmp-mcp-architecture-gate.sh`.

The 2026-08-28 conformance audit, the `kmp-mcp` layer map for #404 and the
ChronoLoom labels target are dated records of finished work; they are in the
[archive](../archive/README.md#architecture-records).

## System map

```mermaid
flowchart TB
    U[User] --> H[Agent host]
    P[Plugin] --> H
    S[Skills and host workflows] --> H
    H -->|MCP over local stdio| M[kmp-mcp]

    M -->|embedded calls| EK[Embedded kernel]
    EK --> ES[(SQLite)]
    EK --> V[Capability-guarded loopback viewer]

    M -->|remote gRPC| KS[KernelMemoryService]
    GW[Optional Streamable HTTP MCP gateway] -->|gRPC mTLS| KS
    C[Remote MCP client] -->|HTTPS and OIDC JWT| GW
    KS --> N[NATS JetStream]
    KS --> VK[(Valkey)]
    KS --> N4[(Neo4j)]
    KS -. OTLP .-> O[Operator collector]
```

The plugin is not a kernel adapter. It packages discovery and orchestration.
`kmp-mcp` is the protocol boundary. Both composition roots call the same
application use cases through the MCP contract. Backend availability is
explicit: `kmp_summaries_audit` and `kmp_curate` are unavailable over gRPC
(they answer `unavailable`), and the embedded loopback viewer needs the local
kernel. The live `tools/list` defines discovery.

## Layer ownership

| Layer | Responsibility | Authoritative code |
|:--|:--|:--|
| Host plugin | Discovery, single MCP ownership, skills and human workflows | `plugins/kmp` |
| MCP adapter | JSON-RPC framing, schemas, pagination projection and backend selection | `crates/kmp-mcp` |
| Memory API | Versioned record and recall requests/views | `crates/kmp-memory-api` |
| Application | Ingest, wake, ask, temporal traversal, trace and inspect use cases | `crates/kmp-application` |
| Domain | Memory objects, relations, temporal coordinates and invariants | `crates/kmp-domain` |
| Ports | Persistence and projection interfaces | `crates/kmp-ports` |
| Embedded composition | In-process application plus local adapters | `crates/kmp-embedded`, `crates/kmp-adapter-embedded` |
| Enterprise composition | gRPC service plus Neo4j, Valkey and NATS adapters | `crates/kmp-server`, `crates/kmp-transport-grpc`, `crates/kmp-adapter-*` |
| HTTP gateway | OIDC authentication and tool-level authorization before gRPC forwarding | `crates/kmp-mcp-http` |

## Embedded write path

```mermaid
sequenceDiagram
    participant U as User
    participant A as Agent + skill
    participant M as kmp-mcp
    participant K as Embedded kernel
    participant S as SQLite
    participant B as .kmp/memory.jsonl

    U->>A: Remember a decision and its why
    A->>M: kmp_inspect(about, existing ref)
    M->>K: typed inspect query
    K->>S: read object, relations and evidence
    S-->>A: auditable prior context
    A->>M: kmp_write_memory(..., read_context)
    M->>M: validate intent and relation quality
    M->>K: canonical ingest
    K->>S: append event + synchronous projection
    S-->>K: durable commit
    K->>B: atomically publish project bundle
    K-->>A: accepted + read_after_write_ready
```

The commit-native bundle is maintained only for a project-scoped store. A
rejected validation does not create a partial write.

## Evidence-first read path

```mermaid
sequenceDiagram
    participant U as User
    participant A as Agent + skill
    participant M as kmp-mcp
    participant K as Kernel
    participant S as Store

    U->>A: Why did the rollback fail?
    A->>M: kmp_ask(about, question)
    M->>K: typed Ask query
    K->>S: retrieve direct evidence
    S-->>K: evidence + typed graph neighborhood
    K->>K: deterministic selection and byte-bounded projection
    K-->>M: refs, proof, evidence or UNKNOWN
    M-->>A: schema-checked response
    A-->>U: answer in the user's language
```

KMP does not generate the final answer. Direct evidence determines eligibility;
typed relations and their stored `why` can improve ordering and explain the
path. The agent generates conversational prose from the returned proof.

## Temporal model

Every recorded entry has an `observed_at` coordinate. Dimensions group entries
by task, process, episode or another explicit scope. Read as labels, a
coordinate's `dimension` kind is the key and its `scope_id` the value, and
`kmp_wake` returns the catalogue of labels the abouts it read carry, so a
writer reuses what exists instead of naming it again. A label decided late
is put on an entry with `kmp_relabel`, which adds and removes
`contains_entry` edges and never rewrites the text: the added label inherits
the entry's clocks, so its time does not move, and the edge carries the why
and `method: kmp_relabel` while the event log keeps who did it when. Temporal reads use a
cursor and return visible pagination state; a partial page is never presented
as a complete interval.

`kmp_time` moves through stored time: its `goto`, `near`, `rewind` and
`forward` moves map to the kernel's four temporal reads. `kmp_relate` reads what the memories of several abouts have to do with
each other inside a span, off the labels they share — the same dimension
kind and the same scope — and the clocks they read,
since abouts are never joined by relations. `kmp_trace` and `kmp_inspect`
audit graph structure and evidence. Semantic
Ask is not a substitute for temporal navigation: it enumerates nothing. It
does stand where it is asked — `as_of` at an instant, `interval` within a
half-open span, `axis` on one of the four clocks (`occurred`, `observed`, `ingested`,
`validity`) — so a question that carries
a date is answered from what was in effect then, with supersession and expiry
read as they stood then and the proof declaring where it stood. `known_by`
adds a second bound on `ingested` or `observed`: what was in force on Tuesday,
by what the memory held on Tuesday.

## Backend selection

```mermaid
flowchart LR
    START[kmp-mcp starts] --> B{KMP_MCP_BACKEND}
    B -->|fixture, debug and eval-hooks builds only| F[Reference fixtures; no persistence]
    B -->|grpc| R{Endpoint set?}
    R -->|no| FAIL[Fail fast]
    R -->|yes| G[gRPC kernel]
    B -->|embedded or unset| E[Embedded kernel]
    E --> D{Existing FORMAT_VERSION?}
    D -->|SQLite| X[Open SQLite]
    D -->|unsupported format| L[Reject untouched; use an archived exporter]
    D -->|no| Q[Fresh SQLite in shipped binary]
```

An endpoint may select gRPC when the backend is otherwise unspecified. Invalid
explicit combinations fail instead of silently opening a different store. A
release binary accepts only `embedded` and `grpc`; any other value, `fixture`
included, stops startup with the accepted values. Under gRPC the CLI verbs that
work on the local store (`export`, `import`, `snapshot`, `demo`, `viewer`, …)
refuse to run.

## Trust boundaries

| Boundary | Embedded | Enterprise |
|:--|:--|:--|
| Agent to MCP | Same-machine stdio | Same-machine stdio or remote HTTPS MCP |
| MCP to kernel | In-process call | gRPC with optional TLS/mTLS |
| User authorization | Agent host and local filesystem policy | OIDC scopes/resource grants at HTTP gateway; operator policy for direct gRPC |
| Persistence | Local filesystem | Neo4j, Valkey and NATS credentials and network policy |
| Human inspection | Loopback viewer with a random, process-lifetime capability | Operator-selected interfaces and telemetry |
| Failure mode | Store, format or lock errors | Network, identity, storage and projection failures in addition to domain errors |

## Deployment views

- [Embedded KMP](../embedded/README.md) defines the local composition.
- [Enterprise KMP](../enterprise/README.md) defines the remote composition.
- [Enterprise security](../enterprise/security.md) defines network and identity
  boundaries.
- [Enterprise observability](../enterprise/observability.md) defines the
  diagnostic boundary.

## Runbooks

- [MCP tools are missing](../runbooks/mcp-tools-missing.md)
- [Recover or move an embedded store](../runbooks/embedded-recovery.md)
- [Deploy or update enterprise KMP](../runbooks/enterprise-deployment.md)

Runbooks use the live CLI, chart and CI scripts as authority. If a command has
drifted, update the runbook in the same change that updates the executable
contract.
