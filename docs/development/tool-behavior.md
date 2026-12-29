# Tool behavior in detail

What the `kmp-mcp` tools guarantee, for people who change them or build on
them. To use KMP, start with [the tools](../concepts.md#the-tools). The
running server's `tools/list` is the authority on names and arguments, and
`kmp_guide` explains one topic at a time.

- exposes `kmp_ingest`, `kmp_write_memory`, `kmp_wake`, `kmp_ask`,
  `kmp_time` (moves `goto`, `near`, `rewind`, `forward`),
  `kmp_relate`, `kmp_trace`, `kmp_inspect`, `kmp_condense`, `kmp_relabel`,
  `kmp_summaries_audit`, `kmp_curate`,
  `kmp_guide`, `kmp_view_open`, `kmp_view_apply_intent`, and `kmp_view_get_state`;
- in debug and `eval-hooks` builds, can serve explicit fixture-backed KMP
  responses, embedded from the contract's reference examples;
- can use a gRPC kernel when `KMP_KERNEL_GRPC_ENDPOINT` is set
  (experimental);
- live mode calls the typed `KernelMemoryService` gRPC API directly;
- live `kmp_ask` returns a deterministic citation-oriented answer or
  `UNKNOWN`, not a generated answer; complete bodies are canonical in
  `proof.evidence`, joined from `because[].ref` and
  `proof.path[].evidence_refs`; successful asks expose retained recall terms
  and contributing semantic relation types in `proof` without exposing scoring
  internals; entry claims and stored evidence are both searchable and remain
  distinguishable through `proof.evidence[].metadata.proof_role`, and the
  same metadata says how an item was retrieved: `reached_by` marks proof the
  question never matched on its own words, `bridged_terms` names the word
  pairs a lexical-bridge table crossed a language with, `restated_from` names
  a declared restatement, and `matched_via: summary` with `summary_terms`
  names the question's words a writer's English `summary_en` supplied;
- `kmp_relate` reads what the memories of several abouts have to do with
  each other, off what they share and declared by nobody: the facts of the
  selected abouts within `interval` on `axis` with the lifecycle state they
  had at its end, the relations each about declared between its own facts,
  coordinate relations between facts of different abouts inside a scope they
  share (`before`, `after`, `during`, `concurrent`, `same_sequence`,
  `same_rank`, or the bare `shares_scope`), and tensions — facts that still
  stand and that a declared `contradicts` joins. Nothing is ranked by a
  question; every relation carries a `why` a reader can check against the
  coordinates, and the proof says which abouts were read and which had
  nothing inside. It also proposes, and never stores, links between facts of
  different abouts that share a key — an identifier rare across the span, an
  English summary that matches, a proper name both carry — each with the
  signals that read it, a weight and a `why`, at most three per fact; a
  writer may declare one with this as the proof. Pages by position over
  facts, declared, coordinate, tensions and proposed in that order;
- `kmp_relabel` changes the labels one memory stands in without rewriting
  its text: labels to add and take off as `key: value` pairs, and a `why`.
  The kernel reads the memory's coordinates and the about's catalogue
  itself and refuses, naming what the memory stands in, a label it already
  stands in, one it does not, a value already used under another key, and
  taking its last label off; a new label that resembles one the catalogue
  holds is refused under strict and written with a warning otherwise. A
  label added late inherits the memory's clocks — its time does not move —
  and the edge it adds carries `method: kmp_relabel` with the why, while the
  event log keeps who did it when. The result says what was added and
  removed, every label the memory stands in now, and which were created;
- one relation may cross an about, and only through `kmp_write_memory`:
  `same_event_as` or `same_entity_as` to a ref of another about, class
  `evidential`, with `why`, `evidence` and the `kmp_relate` proposal in
  `read_context.relate_proposals`. The edge lives in the writing about and
  carries `method: kmp_relate:<signals>`; the kernel verifies the other ref
  exists and admits nothing else across abouts; raw `kmp_ingest` is held to
  the boundary before it reaches the backend. `kmp_relate` shows the edge as
  declared, `kmp_ask` cites through it across abouts as it cites a declared
  restatement, and `kmp_trace` between the two abouts walks it;
- `kmp_ask` and `kmp_wake` stand where they are asked: `as_of` names an
  instant (`time`, or `ref` for that entry's own instant), `interval` a
  half-open span `[start, end)` with either side open, and `axis` the clock
  (`occurred`, `observed`, `ingested`, `validity`; omitted, the compatible
  precedence). Only what falls inside competes, the ranker's collection is
  the span's own, supersession and expiry are read as they stood then, and
  the proof declares it in `proof.interval`, `proof.as_of` and `proof.axis`;
  an `UNKNOWN` within an interval names the nearest match outside it in
  `proof.nearest_outside`. So does one over a memory that is not in force
  yet, with its `valid_from` on the `validity` clock. An instant and a span together, or an axis
  alone, are refused;
- `known_by` puts a second bound beside `as_of` or `interval`: a `time`,
  inclusive, on `ingested` or `observed`. Only what stands in the selection and
  had become known by then competes; an entry without that clock is left out.
  A relation follows the same rule, so a replacement recorded later retires
  nothing. The proof declares it in `proof.known_by`, and an `UNKNOWN` it
  caused names the memory in `proof.nearest_outside` with the instant it became
  known. Alone it is refused: `as_of` on the same clock already reads that;
- `kmp_ask` and `kmp_wake` preserve a stable core and fill a deterministic
  semantic prefix under `budget.max_bytes` (10,000 by default); expandable
  proof returns `projection.page.next_cursor`; `budget.max_bytes` is the
  cross-host hard ceiling;
- `kmp_wake` returns `labels`, the catalogue of the abouts it read: each
  label the entries stand in, a coordinate's `dimension` kind as the key and
  its `scope_id` as the value, with how many entries stand in it and the
  latest `observed_at`; the current about first, then by use. Read it before
  naming a label on a new memory; the most used labels are the first
  expansion the packet fills, the rest follow the causal spine, run ids last
  of all, and `projection` says what did not fit;
- `kmp_write_memory` takes `labels`, `key: value` pairs for any facet that
  catalogues the about beside the well-known `scope.process`, `scope.task`
  and `scope.episode`; each becomes a coordinate with the write's clocks, a
  value reused under another key is refused, and the response lists the
  labels written and, after a commit, the labels created; a new label that
  resembles one the about holds — the same identifier up to case and
  separators, or the same value under another key — is refused by a strict
  write naming both labels and written with `labels.resembling` by a lax
  one, unless `options.labels_new` insists (`kmp_ingest` takes the same
  choice as `label_policy: warn | refuse`);
- dimension scope defaults to `current_about`; `abouts` requires a non-empty
  about list; `all_abouts` is explicit and uses the kernel memory about index,
  which resolves `include` by dimension kind and `scope_ids` by exact id; the
  proof names the abouts a recall read in `proof.abouts_selected`, the
  current one first, and, bounded by `as_of` or `interval`, the ones with
  nothing inside it in `proof.abouts_empty_in_selection`;
- `kmp_inspect` keeps the typed object stable and pages evidence, outgoing
  links, incoming links and typed raw audit refs under `budget.max_bytes`;
  partial pages report the complete size and an opaque continuation cursor, so
  callers can continue or raise the ceiling without probing;
- temporal `include.raw_refs=true` returns typed raw audit refs for the selected
  entries, and an optional `axis` selects occurred, observed, ingested or
  validity time without fallback;
- clients that negotiate `io.modelcontextprotocol/ui` receive ChronoLoom as a
  self-contained `ui://kmp/chronoloom.html` MCP App. Its visual projection data
  tool is app-only and returns only a bounded receipt in model-visible text.
