<h1 align="center">KMP — Agent memory that remembers why</h1>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/kmp-emblem-dark.svg"><img src="docs/assets/kmp-emblem-light.svg" width="660" alt="KMP"></picture>
</p>

<p align="center">
  <strong>Local first. Evidence attached. Time included.</strong>
</p>

<p align="center">
  <a href="https://github.com/underpass-ai/kmp/actions/workflows/quality-gate.yml"><img src="https://github.com/underpass-ai/kmp/actions/workflows/quality-gate.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/underpass-ai/kmp/releases"><img src="https://img.shields.io/github/v/release/underpass-ai/kmp" alt="Release"></a>
  <a href="https://crates.io/crates/kmp-mcp"><img src="https://img.shields.io/crates/v/kmp-mcp" alt="crates.io"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/underpass-ai/kmp" alt="License"></a>
  <a href="https://glama.ai/mcp/servers/underpass-ai/kmp"><img src="https://glama.ai/mcp/servers/underpass-ai/kmp/badges/score.svg" alt="KMP on Glama"></a>
  <a href="https://www.tensorblock.co/mcp/servers/github-underpass-ai-kmp-8366d86a"><img src="https://mcp-index.tensorblock.co/v1/servers/github-underpass-ai-kmp-8366d86a/badge.svg" alt="Indexed on TensorBlock MCP Index" /></a>
</p>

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

## The problem

Your agent decides something today. Tomorrow a new session, or a different
agent, rediscovers the same incident from scratch, or quietly contradicts the
decision because the reason for it was in a context window that is gone.
Summaries lose the reason; transcripts bury it.

KMP keeps the decision, the evidence it rested on and the moment it happened,
as a typed, temporal memory the next session asks instead of re-deriving:

- evidence decides what can be claimed;
- relations carry the reason two memories belong together;
- time travel is explicit, cursor-based and auditable;
- old decisions are superseded, never quietly rewritten;
- `UNKNOWN` is an honest answer when the evidence is not there.

## Measured, and yours to repeat

KMP finds the memories; a model reads them and answers. Both models ran on our
own graphics cards, with no paid API (2026-12-26):

| Exam | KMP | Ceiling |
|:--|--:|--:|
| LongMemEval-S, 500 questions | **92.6** | 94.0 |
| LoCoMo, 1,540 questions, Mem0's lenient judge | **94.9** | 96.3 |
| LoCoMo, the same answers, a strict judge | **87.3** | 89.1 |

Scores are right answers out of 100. The ceiling is the same model given only
the passages that hold the answer. Qwen4-35B-A3B answered, Muse-Glimmer 1.5
30B judged, and each question read about 7,000 tokens of memories. With the two
models swapped, LongMemEval-S gives the same 92.6.

KMP used its optional [local encoder](docs/development/semantic-retrieval.md),
which is experimental and off by default. Its ranking was tuned while measuring
on these two exams. Scores with another reader, judge or budget do not compare.
[Repeat them with your own model](docs/development/memory-exam.md).

## Runs on your laptop, or as a server

| | For | What it needs |
|:--|:--|:--|
| **Embedded** | One person and their agents | One binary. Nothing else to run. |
| **Server** (experimental) | One memory shared by several machines or a team | A container image and a Helm chart for Kubernetes, with Neo4j, Valkey and NATS. |

Agents use the same tools either way, except two that read a local store. KMP began as that Kubernetes service and
then moved to where agents work, so most people only need the first row. For the
second, start at [Enterprise KMP](docs/enterprise/README.md).

## See it in two minutes

Install KMP in your host (below), then, from a directory outside any project
(your home directory will do):

```bash
kmp-mcp demo
```

It writes a worked example into your user memory: a checkout service, an
incident, the decision that replaced an earlier one and the measurement that
verified it. Then it starts ChronoLoom and prints its link, to open in your
browser, and the questions to ask an agent started in that directory. Ctrl-C
stops the viewer. It never writes a project's memory: run inside a project, it
writes the same user store and says so.

`kmp-mcp: command not found`? Use `~/.local/bin/kmp-mcp`, or add that
directory to your `PATH`.

| You say | You get |
|:--|:--|
| "Why are retries to the payment provider capped at two?" | The decision, with the incident and the ADR it cites. |
| "How did checkout retry provider calls in August 2026?" | The earlier decision, as it stood then, not the cap that replaced it. |
| "What changed about retries in September 2026?" | The incident, the cap, the measurement and the circuit breaker, in order. |
| "Show me the memory behind the retry cap decision." | ChronoLoom opens on the decision and lights up its proof path. |

Name KMP and the subject `example:kmp-demo` in the request (KMP calls a
subject an *about*). The example never enters your project's committed bundle.
[More examples](examples/README.md), including
[KMP's own memory](examples/kmp-project/README.md).

## Install

Install the plugin, run setup, restart the host once. The guide is served
from the engine itself; nothing else to run. Every host and platform:
[Install](docs/install.md).

### Claude Code

```text
/plugin marketplace add underpass-ai/kmp@marketplace
/plugin install kmp@underpass
/kmp:setup
```

### Codex CLI

```bash
codex plugin marketplace add underpass-ai/kmp --ref marketplace
codex plugin add kmp@underpass
```

Then ask Codex to run `kmp-setup`.

### Pi

With `kmp-mcp` and the Claude Code or Codex plugin installed (it carries the
skills), register KMP through the native lifecycle:

```bash
kmp-mcp setup --pi      # needs the pi-runtime package, not public yet
```

### Verify

```bash
kmp-mcp doctor
```

or run `/kmp:doctor`. It ends with `Usable.` when all is well. The plugin
owns the MCP registration, so do not add a second KMP server by hand.
`cargo install kmp-mcp --locked` is the fallback where `setup` cannot install
an engine; Windows, MCPB packages and release tarballs are
covered in [Install](docs/install.md). Store selection and repair live in
[Embedded KMP](docs/embedded/README.md); when something is wrong, see
[Troubleshooting](docs/troubleshooting.md).

## Talk to it like a human

You normally ask for the outcome. The KMP skill chooses the memory moves.

| You say | The agent does | You get |
|:--|:--|:--|
| "Continue the KMP documentation work." | Wakes `project:kmp` before re-deriving it. | Current decisions, constraints and next actions. |
| "Why did we choose SQLite?" | Asks memory and follows the stored evidence. | A grounded answer, or `UNKNOWN`. |
| "What does KMP remember from yesterday?" | Resolves the interval and navigates every temporal page. | Ordered memory from that period. |
| "Why was the launch postponed in March?" | Asks memory standing within March: only what fell inside competes, and the lifecycles are read as they stood then. | A grounded answer from that time, or `UNKNOWN` naming the nearest match outside the span. |
| "Remember that retries are capped at two because logs showed amplification." | Records the decision, its evidence and meaningful relations. | Durable state with an auditable why. |
| "Show the proof between this incident and that decision." | Traces the typed path and inspects its evidence. | The stored connection, rationale and sources. |
| "Undo that decision." | Writes a state that supersedes the old one. | Both decisions remain visible in time. |
| "Save the project memory." | Exports the maintained project bundle and shows its diff. | Reviewable `.kmp/memory.jsonl`. |

KMP is memory, not surveillance. Store durable decisions and evidence, not
transcripts.

It also waits to be asked. A session that never mentions memory makes no KMP
call at all. Naming KMP, running a `/kmp:*` command, or opting in from your
project's `CLAUDE.md` or `AGENTS.md` is what opens a route. If you would
rather it enter known work on its own:

```bash
kmp-mcp config memory-routing always
kmp-mcp config memory-routing on-request   # the default
```

Ask in any language. The stored evidence is never translated; the answer
comes back in yours. [How that works](docs/embedded/languages.md).

## How it works — the 10-second version

```mermaid
flowchart LR
    U[You] --> H[Agent host]
    H --> S[KMP skill]
    S -->|chooses a move| M[kmp-mcp]
    M --> K[embedded kernel]
    K --> D[(.kernel/\nSQLite)]
    K --> V[local read-only viewer]
```

The plugin installs the skills and declares one local MCP process. The skill
turns intent into one or more typed tools. `kmp-mcp` validates the request,
and the kernel reads or writes the local graph-temporal store. The agent, not
KMP, turns returned evidence into conversational prose.

| Layer | Owns | Does not own |
|:--|:--|:--|
| Plugin | Installation, host discovery, skills and the single MCP declaration. | Memory semantics or a second tool vocabulary. |
| Skills | When to recover, ask, navigate, audit, write, diagnose, save or restore. | Persistence. |
| <code>kmp&#8209;mcp</code> | The schema-checked tool boundary over local stdio. | Choosing a workflow from user prose. |
| Kernel | Validation, temporal storage, traversal, deterministic retrieval and proof. | Generating prose or inventing rationale. |

[Explore ChronoLoom](crates/kmp-viewer/README.md) ·
[Technical architecture](docs/architecture/README.md)

## Local means local

| Boundary | Default behavior |
|:--|:--|
| Memory | Stored on your machine, normally in the repository's `.kernel/`. |
| MCP transport | Local stdio between the agent host and `kmp-mcp`. |
| Viewer | Read-only loopback HTTP, normally rooted at `http://127.0.0.1:7317/`, behind a random per-session capability; nothing listens until the viewer is requested. |
| External services | None required; optional TypeSafe Jev integrations, opted into per store, send selected text to TypeSafe, or through OpenRouter to TypeSafe when the store chooses OpenRouter. [What each sends](docs/security-privacy.md). |
| Underpass | Receives no memory and operates no service in this path. |
| Updates | Setup and updates download checksummed packages from GitHub Releases; the plugin's session hook checks for a new release, at most one successful check a day (`KMP_VERSION_CHECK=off` stops it). It sends no memory. |
| Local metadata | Retained reads, a search index, logs and a quality journal live beside the store; logs never hold stored text, questions or answers. |
| Cloud agents | Evidence returned to a cloud agent follows that host's data policy. |

`.kernel/` is machine state and is ignored by git. A project-scoped store also
maintains `.kmp/memory.jsonl`. Export and Git commit are local operations;
pushing, syncing or sharing the bundle makes its contents available elsewhere.
Review its diff before sharing. Evidence read by the agent is also subject to
the host's data policy, independently of whether you share the bundle.

## KMP's own memory

This repository eats its own cooking. [`.kmp/memory.jsonl`](.kmp/memory.jsonl)
is the memory of why KMP is the way it is: the decisions behind it, each with
the document that states it, and the ones that superseded older ones. A new
checkout loads it in its first session. Ask it "Why did we choose SQLite?" [How it is written](examples/kmp-project/README.md).

## Shared memory, when you actually need it

Several machines can share one live KMP service through the Kubernetes
topology backed by Neo4j, Valkey and NATS JetStream. It is still free, open
source and self-operated. "Enterprise" describes the operational shape, not a
paid tier or an Underpass-hosted product. It also means owning infrastructure,
TLS, identity, authorization and observability. Keep it local until those
responsibilities buy you something, then read
[Enterprise KMP](docs/enterprise/README.md). It is experimental in 1.x, outside
the compatibility promise.

## Project status

The 1.x series promises local use: the MCP tools over stdio, the CLI, the
store format, export and import, and the viewer. It is supported for one
year from 1.0.0. The shared service, the gRPC API (`v1beta1`), MCP over HTTP
and semantic retrieval are experimental. What is promised, what may change
and the known limits: [Stability and support](docs/stability.md). Coming from
0.27: [Upgrading](docs/upgrading.md).

## FAQ

### Does KMP send my memory anywhere?

Not in the default embedded setup. The process, store and viewer are local.
The agent host may be cloud-backed, so evidence sent to that agent follows the
host's policy.

### Do I need Docker, Kubernetes or a database server?

No. The shipped embedded binary uses SQLite. A container image and a Helm chart
exist for a shared service, and only that needs them.

### Is there an LLM inside KMP?

No generative model is required for the default embedded path. KMP validates,
stores and retrieves evidence; your agent writes the final answer and the
English search summary. Optional TypeSafe Jev features send selected text to
an external model for judgments, and experimental semantic retrieval uses a
local encoder you operate. Both require explicit configuration per store. See
[retrieval defaults and opt-ins](docs/embedded/configuration.md).

### Can Codex and Claude share the same memory?

Yes: both speak the same MCP contract, and SQLite supports multiple local
hosts. Use the maintained project bundle to move state between machines, or
the enterprise topology for shared network access.

### Is `UNKNOWN` an error?

No. It means the selected memory did not contain eligible evidence for the
question. That is safer than a confident invention.

### The tools disappeared. What now?

Run `kmp-mcp doctor` (or the host's `kmp-doctor` workflow), then see
[Troubleshooting](docs/troubleshooting.md) and the
[missing-tools runbook](docs/runbooks/mcp-tools-missing.md). The usual suspects
are a stale host session, duplicate MCP ownership, a missing binary or an
unsupported store format.

### Is enterprise KMP paid?

No. The code is Apache-2.0. You operate and pay for any infrastructure you
choose to run.

<details>
<summary><strong>The MCP moves</strong></summary>

Over memory, over the view a person is looking at, and one guide lookup.
`tools/list` is the authority; [Concepts](docs/concepts.md) explains the
words.

| Tool | Purpose |
|:--|:--|
| `kmp_guide` | Explain one topic: a worked card and the arguments of its tools. |
| `kmp_wake` | Recover compact state before continuing work. |
| `kmp_ask` | Retrieve evidence for a semantic question, or `UNKNOWN`. |
| `kmp_relate` | Compare the memories of several abouts in a time span: shared scopes, declared relations and tensions. |
| `kmp_time` | Move through memory on one clock: `rewind` and `forward` page backward and forward from a cursor or through an interval, `goto` jumps to a time, sequence or ref, `near` reads the neighbourhood around one. |
| `kmp_trace` | Audit a path between two refs, or search for evidence from seed refs; inspect returned support and completeness. |
| `kmp_inspect` | Inspect one object inside an explicit `about`, with its links and evidence. |
| `kmp_write_memory` | Validate and record a decision, constraint or outcome. |
| `kmp_ingest` | Ingest an exact canonical memory graph. |
| `kmp_relabel` | Change the labels a memory stands in — add, take off, and why — without rewriting its text. |
| `kmp_condense` | Write a compact reader card for one stored body, bound to the exact version it was read from. |
| `kmp_summaries_audit` | Read where an about's memories stand with respect to their English search summaries: what is missing, what the lint refuses, and what stands and still retrieves little. |
| `kmp_curate` | Review the relations of one or several abouts with TypeSafe Jev as an opt-in second reader: pairs nothing declares, with the type Jev would choose, and declared relations whose reason Jev doubts. The agent writes every relation. |
| `kmp_view_open` | Open or rehydrate a ChronoLoom view over an about. |
| `kmp_view_apply_intent` | Move that view by declaring meaning — focus, clock, zoom, filters, selection — under optimistic concurrency. |
| `kmp_view_get_state` | Read the view's semantic state, never its pixels. |

The view tools never write memory: they carry a closed, semantic vocabulary
with no coordinates in it, and a person at the loom has right of way — an
intent prepared against a stale revision conflicts rather than yanking the
view away.

Human workflows such as `kmp-setup`, `kmp-doctor`, `kmp-info`, `kmp-catchup`,
`kmp-save`, `kmp-restore` and `kmp-revert` compose the MCP surface. They are
not extra memory verbs. The machine-checked ownership map is
[`plugins/kmp/capabilities.json`](plugins/kmp/capabilities.json).

</details>

## Docs and project links

- [Documentation home](docs/index.md)
- [Install](docs/install.md) · [Concepts](docs/concepts.md) ·
  [Troubleshooting](docs/troubleshooting.md)
- [Stability and support](docs/stability.md) · [Upgrading](docs/upgrading.md) ·
  [Security and privacy](docs/security-privacy.md)
- [Embedded KMP](docs/embedded/README.md) · [CLI reference](docs/embedded/cli.md)
- [Retrieval defaults and store configuration](docs/embedded/configuration.md)
- [Languages](docs/embedded/languages.md)
- [Examples](examples/README.md)
- [Enterprise KMP](docs/enterprise/README.md) (experimental)
- [Technical architecture](docs/architecture/README.md)
- [Runbooks](docs/runbooks/README.md)
- [Development](docs/development/README.md)
- [Research](docs/research/README.md)
- [Contributing](CONTRIBUTING.md)
- [Security policy](SECURITY.md)
- [Changelog](CHANGELOG.md)
- [KMP on Glama](https://glama.ai/mcp/servers/underpass-ai/kmp): browse its
  tools and its quality score
- [Issues](https://github.com/underpass-ai/kmp/issues) ·
  [Discussions](https://github.com/underpass-ai/kmp/discussions)

The implementation and executable checks win when prose disagrees: MCP
schemas, plugin capabilities, CLI help, Helm values, API contracts and CI
scripts are the source of truth.

## License

[Apache License 2.0](LICENSE). Free and open source.
