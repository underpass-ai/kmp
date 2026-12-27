# kmp-viewer

[KMP](https://github.com/underpass-ai/kmp) is local-first agent memory that
preserves what happened, when and why. This crate is **ChronoLoom**, its local,
read-only visualizer: the same graph-temporal memory an agent reads, woven for
a human. Same facade, same semantics, no parallel read model.

## Memory you can see

ChronoLoom places each memory once on its owning about plane. Perspective orbit
and a flat camera share the same exact UTC window and selection. Up to five
additional abouts can be explicitly compared; ordinary labels filter entries.
The three semantic detail levels remain: Atlas bins, Episode clusters and Moment entries. The
application owns this bounded, paginated projection: the browser never walks a
whole about or a depth-four graph to manufacture it, although the server still
reads the whole about for each new time window (see [Limits](#limits)).

The inspector is labelled **Current record**: its status and links include
updates outside the scene's time window. The clock and UTC window bound the
scene; dated memory reads establish what was known at an earlier instant.

Ask Codex or Claude to show the memory behind a decision: the agent can focus
the relevant evidence and light up its proof path in ChronoLoom. The view stays
shared. A prominent human/agent panel names the last actor and the reason for
its move. Taking control checks the revision you saw, keeps the frame and
preserves undo of the actual semantic move. This attribution is not an exclusive
lock or a claim that an agent is connected.

Loading feedback covers clock changes, added or removed about layers, and
evidence reads. The previous content dims while reads finish, then fades into
the updated scene. Reduced-motion preferences disable the animation; the
status remains visible and is announced to assistive technology.

Five reading moves sit on top of the loom:

- **Travel** — a shared time window on the density strip; move or resize it
  to compare the same interval across abouts on the selected clock. On
  Validity it shows every memory whose interval overlaps the window, also
  those that ended inside it.
- **Audit** — two clicks pick a claim and where it should lead; every hop of
  the kernel's trace renders with its why, evidence and confidence, the path
  highlighted in the scene.
- **Paths** — an agent asks `kmp_view_apply_intent` for `paths` from one
  fact (to another, optionally); the view runs `kmp_curate` `mode: paths`
  over its planes and draws every chain: declared steps solid, steps
  TypeSafe Jev proposes dashed with their type and confidence, avoided
  declarations dotted. **Declare…** on a proposed step opens a form for your
  own why and evidence and composes the exact `kmp_curate` apply call for
  the agent to run. The loom never writes memory, so the write keeps the
  writer's review and Jev's re-read. **Put away** clears the paths.
- **Search** — plain words or `kind:` / `dim:` / `id:` over the memories the
  window has loaded at Memories detail (grouped levels load none, and the
  search says so); Enter frames the hits and the scene steps everything else
  back.
- **Lens and compare** — elapsed time remains proportional; event-density
  compresses silence on a non-uniform axis. Two pinned instants remain on
  screen with entry, relation, validity and evidence diffs.

Optional observability series share the same time range. Every
series retains its exact unit and scope, and exemplars resolve to the operation
that emitted them; the viewer does not infer health or causality from temporal
alignment.

Edges wear their semantic class — causal blue, evidential green,
motivational violet, procedural teal, constraint amber, structural quiet —
and node kinds wear the wire's own names in both themes.

Without WebGL the 3D scene says it cannot start; layers, labels, search, the
time window and memory detail keep working. If the browser takes the graphics
away later, the scene says so and is drawn again when they return. A state the page is in (a store
with no memory, a read that left older memories out, an ended session, a lost
connection) stays in the status bar until it changes. When an about holds
more memories than one read takes (65,536), the window still spans them all
and the status bar says how many of how many it shows.

## Why in-process

Mounted inside the agent session, the viewer sees every write the moment it
projects and reads through the exact same kernel facade. There is no second
database connection, daemon, sync protocol or parallel interpretation of
memory.

`MemoryViewerServer` wraps one memory facade and serves it on a listener you
bind — generic over the same stores as the application service, so the
embedded edition mounts it over its selected local engine and another edition
can mount it over its own composition unchanged.

The usual way in is [`kmp-mcp`](https://crates.io/crates/kmp-mcp): every
embedded MCP session can serve the viewer over its own kernel at
`127.0.0.1:7317`, but listens on no port until the viewer is requested. The
first `kmp_view_open` (or `kmp-mcp viewer`, or `kmp-mcp demo`) binds it and it
stays up for the session. When another session already owns that default,
a new session or `kmp-mcp demo` takes a free loopback port instead, while
`kmp-mcp viewer` stops with an error: pass it a free address. The session's printed
link carries a random capability for that process only; `kmp_view_open`
returns the same link when the host hides server output, and
`kmp_view_get_state` does once the viewer listens. A view opened with its own
`view_id` adds `&view=` to the link, and the page shows that view. The first
browser request exchanges the capability for an HttpOnly, SameSite cookie and
redirects to the URL without it. A local process with only the port gets `401`. `KMP_VIEWER_ADDR`
moves it to an explicit address (and refuses if that address is busy); `off`
declines it.
An MCP host that negotiates the Apps extension can instead open the identical
self-contained renderer from `ui://kmp/chronoloom.html`; no localhost browser
is required, and the bulk visual chunks stay in app structured content.

## A deliberately small surface

A hand-rolled HTTP/1.1 server bound to loopback, a UI compiled into the
binary with `include_str!`, and no dependency the embedded edition does not
already carry: no HTTP framework, no runtime bundler, no CDN, nothing fetched at
runtime. Three.js and OrbitControls are vendored as one pinned bundle. The render engine is vendored and hash-verified in
`ui/vendor/VENDOR.md`.

Memory reads use GET. Explicit POST routes mutate only the shared view aggregate,
including human handoff and undo; the viewer cannot write memory.

The `/api/nodes` read accepts 1–64 refs in `ids`, joined by commas or as a JSON
array when a ref holds a comma, and an optional `max_edges`:
zero or absent selects 2,048 and larger values are clamped to 32,768. It returns
node headers, a `coordinates` table, `missing`, `omitted`, `incomplete_coordinates`,
`stop_reason` and `scanned_edges`. A batch also stops with `node_budget` after
touching 4,096 distinct nodes, counting the requested refs and every coordinate
scope reached through them; the refs it left unread are `omitted`.
Duplicate refs share work and appear once, in first-requested order. Missing also
includes refs outside the requested about, without exposing foreign metadata.
The entire read uses one store snapshot and loads no canonical bodies or sources.
The response includes an opaque `snapshot`. Subsequent batches send it as
`expect_snapshot`; any intervening commit or reopened observer produces a conflict.
ChronoLoom frames up to 4,096 refs in batches of 64 with one shared 32,768-edge
budget and applies the new window only after every batch succeeds.
A work cutoff is explicit; the browser refuses incomplete framing. Unsupported
adapters return an error instead of synthesizing consistency from separate reads.
The negotiated MCP App uses `kmp_view_read_nodes` / gRPC `ReadNodes` for the same
operation; the tool is absent from the model-facing catalogue.

## Limits

| Limit | Detail |
|:--|:--|
| Size | Promised to stay fluid up to **10,000 memories per about** in 1.x. Larger abouts work but slow down: each new time window reads the whole about on the server, one read at a time. Windowed reading is planned for a later release. |
| One read | At most 65,536 entries of an about. Above that the window still spans them all and the status bar says "Showing the newest 65,536 of N". |
| 3D scene | Needs WebGL. Without it, layers, labels, search, the time window and memory detail still work. |
| Search | Reads only the memories the window has loaded at Memories detail. |
| Writes | None: the viewer never writes memory. **Declare…** composes a `kmp_curate` call for the agent to run. |
| Network | Loopback only, behind a per-process capability link. [Security and privacy](../../docs/security-privacy.md#the-viewer). |

See the [architecture and verification map](../../docs/architecture/chronoloom-shared-scene.md).

## License

Apache-2.0.
