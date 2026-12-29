# Changelog

Notable changes to KMP. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Detailed notes from the early release cycle remain available in the
[`v0.5.0` Git tree](https://github.com/underpass-ai/kmp/blob/v0.5.0/archive/changelog/pre-0.2.0.md).

## [Unreleased]

### Added
- `kmp_ask` and `kmp_wake` take `known_by`, a second bound on when a memory
  became known, beside `as_of` or `interval`: "what was in force on Tuesday, by
  what KMP held on Tuesday" is one question instead of two. It reads on
  `ingested` or `observed`. A replacement recorded after the cutoff does not
  retire the older decision, the proof declares the cutoff in `proof.known_by`,
  and an `UNKNOWN` it caused names what was learned later in
  `proof.nearest_outside`. Without `known_by` nothing changes (#993).

## [1.2.2] - 2026-12-27

### Added
- The Helm chart carries a README, an icon and search keywords, so chart
  directories such as Artifact Hub can show what it is and that the server is
  experimental.
- KMP speaks the current MCP revisions. `initialize` answers with the revision
  the client asks for (`2024-11-05`, `2025-06-18` or `2025-11-25`) instead of
  always the oldest, and a client of the stateless `2026-07-28` needs no
  handshake: `server/discover` and per-request versions work over stdio.

### Fixed
- The experimental HTTP gateway accepts the version header that clients send
  after a handshake; it refused every value but `2026-07-28`. It also answers
  `server/discover`, and names the versions it serves when it refuses one.
- That gateway refuses a request whose `_meta` names a version that its
  `MCP-Protocol-Version` header leaves out or contradicts, as MCP requires.
- The published Helm chart names its version as `appVersion`; it used to show
  the commit hash.

## [1.2.1] - 2026-12-27

### Added
- `kmp-mcp setup` and `kmp-mcp update` install the published engine on Windows
  x86_64, verified against its checksum like on every other platform; they
  used to send the user to `cargo install`. The plugin's bootstrap and
  `scripts/install/install.sh` do the same from Git Bash. CI runs setup,
  update and the connection of Claude Code and Codex on Windows.

### Fixed
- On Windows, setup and update find the user's home when only `USERPROFILE` is
  set, as in PowerShell, instead of refusing `.local/bin` as an unsafe path;
  they start a Claude Code or Codex that npm installed (`claude.cmd`); and
  they replace an engine that open sessions are still running, every time.
- Claude Code on Windows could not start the KMP server: `.mcp.json` named a
  shell script. It now names `scripts/run-embedded-mcp`, for which Windows
  starts the `.cmd` launcher. The plugin's scripts also keep their line
  endings when Git for Windows clones them.
- `kmp-mcp import <file>` brings a bundle in whole or not at all. Cut short, or
  met by another session's write, it kept the events without what the reads are
  made from: every read said nothing had ever been written and no later import
  could repair it. A store left that way by an earlier version still holds
  nothing readable: import the same bundle into a new data directory.
- `kmp_relabel` in a project store publishes to `.kmp/memory.jsonl` like any
  other write. The committed file stayed one event behind, and every write
  after it was refused with `conflict` until `kmp-mcp export`.
- Two sessions relabelling one memory at the same moment can no longer leave it
  without labels, where no read by time finds it. The second one reads the
  labels again, and is refused when its change would take off the last.
- Writing a memory again by its `ref` under other labels takes it off the ones
  it no longer carries. It stayed under them with the old clocks and the new
  text, so a read placed before the update answered with a value nobody had
  written yet.
- Going back to an earlier decision works. When `supersedes` relations go round
  in a ring — SQLite replaces Postgres, later Postgres replaces SQLite — the
  last one declared is in force. Every memory in the ring counted as replaced,
  and `kmp_ask` said `UNKNOWN` about a decision it held.
- `kmp_ask` says when a memory that answers is stored but not in force yet: it
  names it in `proof.nearest_outside`, with the date it starts, under
  `out_of_window`. It said `no_candidates`, as if nobody had written it.
- Sessions writing at once to one about no longer give their memories the same
  `sequence`, which made a read walking by sequence skip some of them.
- A word is found however its accents are encoded. Text with the accent apart
  from its letter, as macOS file names have it, was cut in two and `kmp_ask`
  said `UNKNOWN`. The search index of each store is built again on first use.
- A memory whose `valid_until` is not after its `valid_from` is refused, as a
  relation already was. It was stored and never answered.
- `kmp_ingest` refuses an entry observed more than five minutes in the future,
  as `kmp_write_memory` does.
- The server starts when its log directory cannot be written, and says so. It
  crashed.
- `uninstall --apply` in a project ends well when the only thing left is the
  memory the repository commits, which it keeps on purpose.
- The guides say how `kmp_wake`'s `resume_cursor` is sent back (its `ref`
  alone), and that a label set with `kmp_relabel` applies to the memory's whole
  history. Both said something `kmp_time` does not do.
- ChronoLoom, what the agent sees: the shared view follows every move of the
  person. Going back to where they were before an agent move, clearing a trace
  and clearing a search were not reported, so the agent read an old view and a
  reload brought it back.
- ChronoLoom: the Validity clock shows every memory that held during any part of
  the window. It hid, without a word, those that had already ended.
- ChronoLoom: when an agent moves the view to another about, the window, focus,
  selection, trace and label filter of the old one no longer stay on screen.
- ChronoLoom: the scene paints each memory type and relation in the colour the
  legend shows, in both themes.
- ChronoLoom: "All time" includes memories written after the page was opened,
  and memories dated after 2100 are no longer left out.
- ChronoLoom: grouped views no longer lose their first group while you move, and
  a group names its label instead of an internal id. So does the filter chip.
- ChronoLoom: when an agent moves the window to a date range while a memory is
  selected, the page goes to that range. It answered "applied" and stayed on the
  selected memory, which now remains open in the panel only.
- ChronoLoom: search results follow the window when it changes, and an agent
  move no longer erases what you are typing in the search box.
- ChronoLoom: dates carry their year.
- The link of a view opened with its own `view_id` opens that view. It used to
  open the default one.
- ChronoLoom: moving the window keeps its length and stops at the edge. Each
  press used to halve it. Exact dates outside the data are respected.
- ChronoLoom: if the browser takes the graphics away, the scene says so and
  comes back when they return, instead of staying blank.
- ChronoLoom: evidence, label and about links open their record in the panel
  instead of giving an error, and look different from links to a place in time.
- ChronoLoom: label keys with a space can be filtered, and an agent can focus a
  ref that contains a comma.
- ChronoLoom: choosing a second memory while the first still loads no longer
  ends on the first, and the relation count says how many of them an agent's
  filter lets through ("1/3").
- ChronoLoom: on a phone, the name of who drives no longer runs under the
  buttons.

### Changed
- The ChronoLoom header no longer says "BY UNDERPASS".

## [1.2.0] - 2026-12-26

### Added
- `scripts/performance/memory_exam` repeats the LongMemEval-S and LoCoMo
  end-to-end scores with any local model as reader and judge: one command, the
  benchmarks' own prompts at a fixed commit, no key and no paid service. See
  `docs/development/memory-exam.md`.
- The experimental local encoder can encode memories as they are written:
  `"warm_on_write": true` in `semantic-retrieval.json` makes KMP hand each
  write's texts to the sidecar, in the background, so the first ask no longer
  waits for them. Off unless the store says so. The sidecar also runs without a
  GPU (`--device`), can read only the first N tokens of a text (`--max-tokens`)
  and keeps the vectors it has read in memory. Of the 470 LongMemEval-S
  questions that have an answer, asked with `best_effort`, every passage needed
  was inside the first 7,000 tokens for 466 with the encoder and 432 without it.
- Each `kmp_mcp_tool` log line says what the call waited on: `judged_us` (Jev),
  `store_lock_us` (another writer) and `store_commit_us` (the disk). A field is
  absent when the call did not wait on it.
- `kmp-server` reads the word table between languages, so `kmp_ask` and
  `kmp_relate` over gRPC reach the same memories as a local install with the
  table; until now 3 of 20 questions reached one memory less. The image carries
  the table (13 MB). `KMP_LEXICAL_BRIDGE` names another file or `none`
  (`config.lexicalBridge` in the chart), then comes `lexical-bridge.kmpb` in
  `KMP_DATA_DIR`. The log says which table loaded, and a named file that cannot
  be read stops the server.
- Error lines carry `error_code`, the code the caller got, so a write the store
  refused (`conflict`, `invalid_argument`) reads apart from a store failure.

### Removed
- Hermes Agent is no longer a host: `setup` and `update` refuse `--hermes`, and
  `doctor` does not look for it. Hermes has a memory system of its own, and KMP
  does not fit beside it as an MCP server. This is the one exception to the 1.x
  promise not to remove a flag. If you registered KMP there, undo it with
  `hermes mcp remove kmp` and delete the `kmp-*` folders in its skills folder.

### Fixed
- Helm chart: the server pod is ready only once it accepts gRPC. It was reported
  ready while it still waited for Neo4j, so `helm --wait` ended too early.
- Helm chart: pods that run the KMP image go to amd64 nodes by default, because
  that is the only architecture the image is published for. The HTTP gateway now
  follows `nodeSelector`, `affinity` and `tolerations` too.
- `kubernetes-transport-smoke.sh` passes on an empty database, as the runbook
  asks for, and `CLEANUP_RELEASE=true` now removes what the script installed.

### Changed
- The documentation was checked line by line against the code and corrected:
  what `setup` installs and where, how `demo` shows its link, when the release
  check runs, what each opt-in sends, exit codes, and the recovery and
  deployment runbooks. The README carries scores anyone can repeat, the two
  guide lessons that no longer replayed do so again, and `kmp-mcp demo` suggests
  a question about the past that its example answers.
- `kmp_ask` with `answer_policy:"best_effort"` brings more of what was asked
  into the same room. It left out every memory that shared only a common word
  with the question, however much room was left; now one word of the question
  is enough. It also ranks a head of 128 memories instead of 64 and, after the
  five it cites, puts a short memory ahead of a long one ranked close to it,
  because several short ones fit where one long one does. Nothing is cut or
  dropped. In 7,000 tokens, every memory an answer needs is there for 91.9% of
  470 LongMemEval questions (84.9% before) and 80.8% of 1,536 LoCoMo questions
  (74.3%), with no model. `evidence_or_unknown` and `show_conflicts` do not
  change.
- The write tool and its guide say when an English memory gains from
  `summary_en`. They said to omit it, and a memory that leans on its context
  ("she got it there last Friday") was then found by nobody. A rendering that
  stands alone, with names, real dates and everyday synonyms, was the largest
  gain measured on 387 LoCoMo questions: the right memory in the first five for
  62.0%, against 55.4% without it, and for 70.1% with two more phrasings and
  links that say why.
- `kmp_ask` reads a memory with the reasons written on its links. The why and
  the evidence of an explanatory link now count, for four fifths of their
  weight, as said by both memories it joins, so a question asked in the words
  of the reason finds what the reason is about. It orders what the question
  already reached and admits nothing: what is answered and what is `UNKNOWN`
  do not move. On 387 LoCoMo questions whose store carries links written by an
  agent that never saw the questions, the right memory is in the first five for
  59.0% (49.9% before), and in the first ten for 66.3% (51.5%).
- A page of `kmp_ask` gives its room to the memories before the links that do
  not touch them. Every link with a why went ahead of the evidence, in
  alphabetical order, so on a store rich in links the first page could carry
  five memories and fifteen links, most of them about others. Now the links of
  the cited memories come first, then the ranked memories, then the other
  links. Nothing is dropped: they follow on later pages, and `detail:"compact"`
  counts them as excluded by detail.
- `kmp_ask` reads a short memory with what stands around it. A turn of a
  conversation often answers in words the question does not use, because the
  turn before it said them. The best 64 matches, and the nearest of an
  unanswered question, are ordered again by what each says together with the
  memories right before and after it under its narrowest label of 2 to 64
  memories, and by that label as a whole. It only orders: no memory is let in
  or kept out by it, and UNKNOWN comes as often as before. Label the turns of
  one conversation, or the steps of one run, with a value of their own to use
  it; a store whose labels hold everything, and an ask that names an
  identifier, answer as before. With their sessions labelled, the passages
  needed are among the first five 55 % of the time instead of 51 % (LoCoMo,
  1,536 questions) and 58 % instead of 55 % (LongMemEval, 500). On LoCoMo the
  needed one is the very first slightly less often, 29 % instead of 30 %.
- `kmp_ask` no longer leaves an unanswered question with nothing to go on.
  When no memory states enough of the question to answer it, up to eight of the
  nearest come in `proof.evidence` marked `reached_by=nearest`, after what the
  other routes brought. They are proof to read and never the answer: the answer
  stays UNKNOWN, and the summary says to read them before saying it is not
  stored. One longer than 4,096 bytes is passed over, so the leads share
  a page. A question that used to answer `no_candidates` with such a memory in
  the store now says `no_bearing`. On 90 LongMemEval questions the passages
  needed are among the first five 57 % of the time instead of 54 %, and KMP
  says UNKNOWN exactly as often.
- `kmp_ask` follows the names a question says: when it names what a memory is
  about, the memories about that name, and about the names those mention, come
  right after the two best matches, up to eight. One no word of the question
  matched is marked `reached_by=name` with the name in `reached_via`, so it is
  proof and never the answer; one brought forward from further down is marked
  `raised_by=name`. Anchored asks and questions that name nothing answer as
  before. On 200 questions each, the passages needed are among the first five
  83 % of the time instead of 67 % (2WikiMultihopQA) and 56 % instead of 45 %
  (MuSiQue). The lexical index is `lexical-index-7` and builds itself again on
  the next ask.
- `kmp_ask` reads the later of two memories first when they open with the same
  words and end in another value ("The gateway listens on port 8080", then
  "... port 9090") and nobody declared `supersedes`. They trade places by the
  time each states; neither is withheld or called superseded. A question about
  an earlier state (`first`, `before`, `originally`) keeps the order of the
  text, as does one that names what tells the two apart. On the public
  FactConsolidation single-hop questions the current fact is cited first in 92
  of 100 instead of 57; LongMemEval, LoCoMo, MuSiQue and 2WikiMultiHop do not
  move.
- `kmp_wake` pages labels that name one memory each (run ids and the like: one
  entry, under a key mostly made of such values) after everything else, so a
  page spends its room on memories first. No label is dropped or hidden.
- A write no longer opens the node of every label its about holds: a canonical
  label ref already names its key, and the catalogue is parsed once per write.
  Writing one memory to an about with 1,000 one-off labels goes from 51 to
  18 ms at p50; answers and stored records are unchanged.
- Rust dependencies moved to their current releases, among them tonic 0.14,
  prost 0.14, reqwest 0.13, rusqlite 0.44, async-nats 0.53, OpenTelemetry 0.33,
  jsonwebtoken 12, serde-saphyr 3 and tiktoken-rs 0.12. HTTPS calls now trust the
  certificates of the operating system instead of a list built into the binary,
  so a machine without CA certificates needs its `ca-certificates` package.

### Security
- The update closes RUSTSEC-2026-0592, RUSTSEC-2026-0649, RUSTSEC-2026-0650 and
  RUSTSEC-2026-0659.
- The server image holds only what its binaries load: glibc, libgcc and the CA
  certificates. The shell, the package manager, perl, gnupg and OpenSSL are
  gone, and both the build and the final base are pinned by digest. `kubectl
  exec` with a shell no longer works in it; use `kubectl debug`.
- NATS key signing (`nkeys`), which KMP never used, is no longer compiled in. It
  brought `curve25519-dalek`, the subject of RUSTSEC-2026-0620; the way KMP is
  built was not affected.

## [1.1.0] - 2026-12-01

### Added
- Jev through OpenRouter: a store opts in with `"provider":"openrouter"` in
  `typesafe.json`, the endpoint `https://openrouter.ai/api/v1/systemone`, a
  model as OpenRouter names it (`jev-1.14`) and the new switch
  `OPENROUTER_API_KEY` (else `openrouter.env`). The judged text then passes
  through OpenRouter as well as TypeSafe. An answer must name the model asked,
  as `typesafe/<model>` or with OpenRouter's 8-digit snapshot date. `doctor`
  checks the pin on OpenRouter's page of the model, without the key. A
  `typesafe.json` without `provider` behaves exactly as before (#961).

## [1.0.2] - 2026-11-30

### Changed
- The doctor layout-refusal test now reads the report with wrapping removed (#959).

## [1.0.1] - 2026-11-30

### Fixed
- Compound questions now answer their leading clause as PARTIAL instead of UNKNOWN (#956).

## [1.0.0] - 2026-11-21

1.0 is the first release covered by [stability and support](docs/stability.md).
Its promise covers local use: one `kmp-mcp` process beside your agent, with an
embedded SQLite store on your machine. That means the MCP tools over stdio,
the guide, the CLI, store format 4, bundle format 3, the configuration and the
viewer. The 1.x series is supported for one year from the release of 1.0.0.
Outside the promise, as experimental: MCP over HTTP (`kmp-mcp-http`), the gRPC
API and the gRPC backend, `kmp-server` with the non-embedded adapters, the
container image and the Helm chart, and semantic retrieval. TypeSafe Jev stays
optional: it is off unless a store opts in. Coming from 0.27, read
[Upgrading from 0.27.x to 1.0](docs/upgrading.md) first: it lists the breaking
changes below as before → after tables.

### Changed

Breaking changes come first, grouped by what they touch. Each says what
changed and, where you have to act, what to do.

**Breaking: tools and arguments**

- **The input schema is enforced on every call.** Before any tool reads its
  arguments, the server checks them against the tool's whole input schema:
  types, enums, bounds, patterns, `required`, closed objects and the
  conditional shapes (`tools/list` publishes only part of it, but all of it
  is enforced). Before, only unknown arguments, empty strings, repeats and
  booleans on writes were checked there, and a mistyped guard was read as
  absent:
  `label_policy: ["refuse"]` wrote, `expected_revision: "1"` skipped the
  revision guard, a numeric `valid_until` committed with no bound,
  `source_kind: ["human"]` was recorded as `agent`. Now these are refused as
  `invalid_argument`, reads included: a value of the wrong type (a read switch
  given as `"true"` too), `1.0` where an integer is declared, `null` where the
  schema does not allow it, `budget.max_bytes: 0` (the minimum is 512; it used
  to mean the default), an empty `occurred_at`, `valid_from` or `valid_until`
  and a `rank` above 4294967295 on `kmp_write_memory`, and an unknown key in
  any object, including the nested objects of raw `kmp_ingest` (`metdata`,
  `valid_untill`; the free-form `metadata` maps stay open). A call without
  `arguments` is checked as `{}`. A refused call never takes effect:
  `kmp_view_apply_intent` could change the view and then answer
  `invalid_argument`. What to do: send the declared types and only declared
  keys.
- **Refusals name the field, the rule and the fix.** Every schema refusal
  carries one `feedback` item naming the `field` (`SCHEMA_VIOLATION`, or
  `UNKNOWN_ARGUMENT`, with `allowed` for an enum). Read refusals that carried
  tool codes such as `TIME_INVALID_MOVE` or `READ_INVALID_FIELDS` for those
  cases now carry `SCHEMA_VIOLATION`; `kmp_write_memory` keeps its planner's
  field codes when the planner refuses the same packet. Cross-field rules have
  ids (`write.labels`, `write.evidence`, `write.one-form`, `write.link-class`,
  `write.relations-form`, `write.summaries-form`, `write.summary-content`,
  `time.cursor`, `trace.mode`, `trace.search-mode`, `trace.bidirectional`,
  `ingest.observed`, `ingest.links-only`, `condense.expect`,
  `continuation-alone`): such a refusal reads `Rule \`id\`: … Fix: …` and
  carries `feedback[].rule`, and a writer refusal keeps the planner's code and
  message and adds `rule`. A refusal no longer carries `structuredContent.help`
  or the `Usage help` JSON in its text; an argument refusal by a work tool
  ends with one line, `Help: kmp_guide {"topic":"…"}`, naming the topic of
  the first refused argument. What to do: act on `code`, `field` and `rule`,
  not on the text.
- **Arguments that did nothing are gone** and are refused as unknown
  arguments: `context_id` and `purpose` on every tool (with the `kmp_guidance`
  text block they appended to work results, its usage counters and its
  purpose-steered recommendations); `budget.tokens` on every tool (echoed,
  never filtering) and `limit.tokens` on `kmp_time`; `depth` and
  `budget.depth` on `kmp_wake`, `kmp_ask` and `kmp_relate` (every entry sits
  one hop from its scope, and 1, 2 and 25 answered the same); the top-level
  `depth` of `kmp_time`, which keeps `budget.depth`; `kmp_trace.goal` and its
  `role` alias (traces with different goals answered byte for byte the same);
  `kmp_trace.budget` and `kmp_relate.budget` keys other than `max_bytes`; any
  `budget` on `kmp_curate`. Returned actions no longer repeat them. What to
  do: remove them.
- The former tool names `kernel_ingest`, `kernel_write_memory`, `kernel_wake`,
  `kernel_ask`, `kernel_trace`, `kernel_inspect`, `kernel_remember` and
  `kernel_ingest_context` answer `unknown_tool` (two of them skipped argument
  validation), and the HTTP gateway's alias table is gone with them.
  `kmp_curate` refuses its internal modes (`write_proposals`,
  `judge_expansions`, `prepare_apply`); only `review`, `apply`, `paths` and
  `labels` are callable. What to do: use the `kmp_*` names and the published
  modes.
- **Clock arguments need a zone.** A timestamp with no zone
  (`2026-11-10T09:30:00`, `2026-11-10`) is refused with a message saying a
  zone or `Z` is required; before, it was read as UTC, so a writer in CET who
  meant 08:30Z was stored at 09:30Z. An offset without a colon (`+0100`) is
  refused too. Timestamp arguments carry `"format": "date-time"` in
  `tools/list`; it is an annotation, and the argument's reader still decides.
  What to do: send RFC 3339 with a zone, such as `2026-11-10T09:30:00+01:00`.
- **A write that lost the race for its about is retried by the server, and
  `retryable_conflict` is a new error code.** Several agents writing one about
  used to get `conflict` back for about half their writes (44 to 55 of 90 in
  three runs of six writers). The server now re-plans and commits such a write
  again, up to 12 attempts with a short jittered pause, and answers only when
  it commits or every attempt lost; in a project store a write also waits up
  to 10 s for another session's write to publish the committed bundle
  (`unavailable` past the wait). When every attempt lost, the answer is
  `retryable_conflict`: the store moved, nothing was applied, and replaying
  with the same idempotency key is safe. `conflict` now means "do not replay
  unchanged" only: an idempotency key already accepted with different
  content, a moved view, a guard that needs a decision. The gRPC backend still
  reports both as `conflict`. What to do: replay `retryable_conflict` with the
  same key; never replay `conflict` unchanged.
- **An omitted relation confidence is recorded as `unknown`**, not `high`, on
  `kmp_write_memory` (`memories[].connect_to[]`, `relations[]`) and
  `kmp_curate` apply; the `relations` guide card states that default. Under
  `strict: false` a rich relation of unknown confidence is graded `suspect`.
  What to do: send `confidence` when you know it.
- **`tools/list` states the law of a call once: 7,492 tokens (o200k_base),
  from 12,164 in 0.27.0.** It publishes types, enums, `required` (the
  first-call `required` stays under `if` `continuation` … `else`), the
  `pattern` of `memories[].id`, and a union of distinct JSON types as
  `type: [..]`. It no longer publishes `additionalProperties: false`, other
  `if`/`then`/`else`, `allOf`, `not`, `propertyNames`, conditional
  `anyOf`/`oneOf`, `default`, `title`, or the bounds and patterns
  (`minLength`, `maxLength`, `minItems`, `maxItems`, `uniqueItems`,
  `minimum`, `maximum`, `minProperties`, `maxProperties`); every one of them
  is still refused exactly as before. An object schema without
  `additionalProperties` is closed, which the server instructions say once.
  Tool descriptions are one sentence; what they said beyond it moved to the
  guide cards, and a description names its topic (`Guide topic: …`) only when
  the topic is not named after the verb. Argument defaults are in each card's
  `parameters` lines. `_meta."kmp/errorCodes"` is gone: the closed set of
  error codes, with what to do about each, is `error_codes` in
  `kmp_guide {"topic":"guide"}`. What to do: read a verb's topic with
  `kmp_guide` before its first use.
- **Annotations are true.** `kmp_wake`, `kmp_ask`, `kmp_time`, `kmp_trace`,
  `kmp_relate`, `kmp_inspect`, `kmp_summaries_audit`, `kmp_view_get_state`
  and `kmp_guide` declare `readOnlyHint: true`. `openWorldHint` is false on
  every tool unless the session's store opted into TypeSafe Jev
  (`typesafe.json` and a key); then it is true on exactly the tools that send
  text to TypeSafe: `kmp_curate` and `kmp_summaries_audit`, `kmp_wake` with
  `wake-focus.json`, `kmp_ask` with `rerank.json`, `ask-judge.json` or
  `ask-cross-language.json`, and `kmp_write_memory` with
  `write-relations.json` or `write-expansions.json`. The hint follows the
  configuration the session opened its store with; a change to those files
  takes effect, hint included, from the next session (no
  `notifications/tools/list_changed` is sent). `idempotentHint: true` on
  `kmp_ingest`, `kmp_write_memory`, `kmp_relabel` and
  `kmp_view_apply_intent`; `destructiveHint` and `idempotentHint` are omitted
  where they equal the MCP default.
- Wake and Ask proofs state each ref fewer times: a hop's `evidence_refs` no
  longer repeat its endpoints' detail evidence (`detail:<from>`,
  `detail:<to>`), a detail evidence item that supports only its own ref has no
  `supports`, and `metadata` that only says `proof_role: stored_evidence` is
  omitted. Ids are unchanged. What to do: read a ref where it is stated once.
- A first `kmp_wake` on an about with nothing recorded is no longer an error:
  it answers `isError: false` with a short summary saying nothing is recorded
  there yet, and still names the store it read. Every other read rooted at an
  about the store does not hold (`kmp_ask`, `kmp_relate`, `kmp_time`,
  `kmp_trace`, `kmp_inspect`, `kmp_curate`, `kmp_view_open`) is refused alike:
  `not_found`, "`x` is not an about in this store", with the next steps.
  It used to say "node 'x' not found", or that a ref did not belong to it.
  What to do: match the `not_found` code, not the old wording.
- **A memory whose `valid_from` lies ahead is not yet in force.** It no
  longer moves the about's "now": the store's present is the latest
  `observed_at` or `ingested_at` (an `occurred_at` only where a relation
  carries neither), never a `valid_from`. Such a memory is not served as
  current by `kmp_ask` or `kmp_wake`; `kmp_wake` labels it "not yet in force"
  and `kmp_relate` gives it the state `not_yet_in_force`
  (`FACT_STATE_NOT_YET_IN_FORCE` on the wire) instead of `current`. Before,
  one future `valid_from` served the memory in force as expired with `high`
  confidence. Answers change where an about held such a memory. What to do:
  give `valid_from` only when the source says when a fact takes force.
- `page.entries` on `kmp_wake`, `kmp_ask` and `kmp_time` counts projection
  records (a label, a path step, an evidence item, a state line), not
  memories; the field and the three guide cards say so. What to do: size
  pages in records.

**Breaking: the guide**

- **`kmp_guide` is a stateless topic lookup served from the binary.** It
  takes only `{"topic": <enum>}`; without a topic it returns the topic index.
  `registration_key`, `agent_id`, `context_id`, `context_key` and `fold` are
  refused as unknown arguments, and agent identities, contexts, guide
  revisions and the `served`/`used` delivery records are gone. A card is
  `{summary, topic, ref, text, parameters}`, plus `rules` (its topic's rule
  ids, each with its fix) when the topic has rules, `relation_vocabulary` for
  `relations` and `error_codes` for `guide`; the index is `{summary, topics}`.
  The cards ship inside the engine: `kmp_guide` reads no store, never seeds
  the stored guide and answers the same way on every install, with or without
  a plugin tree or `KMP_PLUGIN_ROOT`. The topics are `wake`, `write`,
  `relations`, `review`, `ingest`, `relabel`, `ask`, `time`, `audit`,
  `trace`, `condense`, `relate`, `curate`, `view` and `guide`. The old `write`
  card is split into `write`, `relations`, `ingest` and `relabel`, with the
  `continuation`, `read_context` and `review_token` prose of
  `kmp_write_memory` in the new `review` topic (resume a write that answered
  `needs_review`), and `audit` into `audit` and `trace`; each card serves only
  the arguments it owns, so every argument is explained by exactly one topic
  and no card answer exceeds about 2,000 tokens. The server instructions drop
  the registration ceremony and say that `kmp_guide {topic}` explains a verb's
  arguments before its first use. What to do: call
  `kmp_guide {"topic": "<topic>"}` and drop the registration arguments.
- **A read never writes the store.** `kmp_inspect` of a guide node on a store
  without the guide answers `not_found` with feedback `GUIDE_UNAVAILABLE` and
  the repair, instead of seeding the guide; `kmp_inspect` is now
  `readOnlyHint: true`. What to do: read the topic with `kmp_guide`, or
  install the longer stored guide with `kmp-mcp guide sync`.

**Breaking: environment, CLI and viewer**

- **Environment switches are strict.** A value kmp-mcp does not accept is
  refused at startup, naming the accepted values: the server does not start
  and every CLI verb but `info`, `doctor`, `--help` and `--version` exits 2.
  `KMP_KERNEL_GRPC_TLS_MODE=mutal` no longer runs plaintext,
  `KMP_LEXICAL_INDEX=0` turns the index off instead of leaving it on, and
  `KMP_VERSION_CHECK=OFF` no longer calls GitHub. On/off switches accept one
  spelling set (`on/off/true/false/1/0/yes/no`) in any case; a blank value
  means unset everywhere but `KMP_VIEWER_ADDR`. `KMP_MCP_OUTPUT_SCHEMAS`
  accepts the on/off set instead of only `0`/`1`; `KMP_MCP_PASSAGES` is
  case-insensitive and blank means unset. `KMP_KERNEL_GRPC_TLS_MODE` accepts
  the words the kernel's `KMP_GRPC_TLS_MODE` accepts (`disabled`/`plaintext`,
  `server`/`tls`, `mutual`/`mtls`); `disable`, `off`, `false`, `none` and
  `m-tls` are refused. A relative `KMP_MCP_DATA_DIR` is refused. `doctor` and
  `info` list the switches in effect; `doctor` fails on a refused value and
  warns about a `KMP_*` name this build reads nowhere. What to do: run
  `kmp-mcp doctor` and fix what its Environment section fails; every switch
  and its values are in `docs/embedded/configuration.md`.
- **Removed switches:** `KMP_MCP_ENGINE` (it could only say `sqlite`),
  `KMP_LEXICAL_MAXSCORE` (MaxScore is always on) and the `KMP_MCP_BACKEND`
  aliases `live` and `fixtures`. What to do: unset them; `doctor` names any
  that are still set.
- **Test and evaluation hooks leave the release binary.** The `fixture`
  backend (`KMP_MCP_BACKEND=fixture`), `KMP_LEXICAL_INDEX=shadow|verify`,
  `KMP_TYPESAFE_CASSETTE`, `KMP_TYPESAFE_CASSETTE_MODE`,
  `KMP_EVAL_PARTNER_FACTS`, `KMP_JUDGEMENT_DEADLINES` and
  `KMP_LATEST_VERSION` exist only in debug builds and with the new
  `eval-hooks` cargo feature, which the memory bench builds. A release binary
  refuses those values and ignores those variables. What to do: build with
  `--features eval-hooks` to evaluate.
- **Local commands refuse a remote kernel.** With `KMP_KERNEL_GRPC_ENDPOINT`
  set (or `KMP_MCP_BACKEND=grpc`), `export`, `import`, `document`,
  `snapshot`, `summaries`, `memories`, `demo`, `viewer` and `consolidation`
  exit 2 saying they work on the local store, instead of answering from a
  store the session never uses; `info` and `doctor` say the memory is not on
  this machine. What to do: unset the remote selection to run them.
- `kmp-server` (experimental) refuses an unknown `KMP_EVENT_STORE_BACKEND`
  (`valkey`, `nats`) or `KMP_LOG_FORMAT` (`compact`, `json`, `pretty`) instead
  of falling back to Valkey or compact logs, and prints a startup failure on
  stderr. What to do: set one of the listed values.
- **The viewer listens only once it is asked for.** A stdio session starts
  with no listener; the first `kmp_view_open` binds `KMP_VIEWER_ADDR` (or
  `127.0.0.1:7317`, falling forward to a free loopback port when it is busy)
  and the viewer stays up for the session. `kmp_view_get_state` and the
  first-write invitation hand out the link only once the viewer listens. An
  explicit address that is unparsable or not loopback is still refused at
  startup; one that is busy now comes back in the `kmp_view_open` result
  (address and reason) instead of ending the session. `kmp-mcp viewer` and
  `kmp-mcp demo` bind as before. What to do: open the viewer with
  `kmp_view_open` before handing out its link.
- The viewer's `/api/graph` and `/api/timeline` routes are removed: no page
  called them, and one answered 80 MB on a 20,000-entry about.

**Breaking: store and files**

- **Retained continuations move** from `agent-users.sqlite3` to
  `continuations.sqlite3` beside the store (for gRPC,
  `agent-users/<endpoint>.continuations.sqlite3` under the user data home). A
  0.27 `agent-users.sqlite3` is no longer opened and is left untouched;
  handles it retained answer `CONTINUATION_UNAVAILABLE`. What to do: start
  those reads again.
- **`kmp-mcp export` never replaces a committed `.kmp/memory.jsonl` whose
  events it would not keep.** In 0.27, an export to the project head (or
  `export .kmp/memory.jsonl --about X`, `./.kmp/memory.jsonl`, a path through
  a symlink, or any path from a store pinned by `KMP_MCP_DATA_DIR`) replaced
  the committed bundle, so a filtered export dropped the other abouts and an
  export from a store behind dropped what a pull had brought. Now every export
  whose destination is a committed `.kmp/memory.jsonl` (named or not,
  filtered or not, symlinks followed, whichever rule chose the store) refuses
  to replace a bundle that is ahead or divergent, exits 2 and names how many
  events of which abouts it would drop; the new `--overwrite-committed` flag
  replaces it anyway. A full export to it first catches the store up with a
  bundle that is ahead. Only the project's own memory lands there: the
  shipped guide and `example:kmp-demo` stay out of every committed
  destination (a whole export from a store pinned by `KMP_MCP_DATA_DIR` wrote
  them in), and `--about` naming a local about is refused there; an export to
  another file keeps them. `kmp-mcp document <about> --out .kmp/memory.jsonl`
  (in any spelling, through a symlink) is refused instead of replacing the
  committed memory with Markdown. Other files are written as asked. What to
  do: export without `--about`, or pass `--overwrite-committed`; a host that
  saves one about over a file holding others must handle the exit 2.
- **A store that lost its database is refused, not restarted empty.** A store
  whose `kernel.sqlite3` is missing or empty beside proof that it held memory
  is refused on open and by `doctor`, and the message names the way out. The
  proof is a `held-memory` file that the first commit writes beside
  `FORMAT_VERSION` (a writable open of a store that already holds events
  writes it too), the telemetry salt, a write-ahead log or an indexed lexical
  index, so a store filled only by `kmp-mcp demo`, `kmp-mcp import` or a
  project rebuild is covered too. A 0-byte database with no such proof is a
  new store, and `doctor` says so.
- **Opening a project store may write to it.** It catches up with its
  committed `.kmp/memory.jsonl`: after a fresh clone or a `git pull` the
  bundle's new events are appended in the bundle's own order, so reads see
  the teammate's memory and writes work, and a write in a session opened
  before the pull catches up first. Before, reads were stale or empty with no
  warning and every write was refused. A write killed between its commit and
  its publish no longer leaves the project memory read-only: the next open (or
  a full `export`) rewrites `.kmp/memory.jsonl` from the store and clears the
  marker when no other session holds the lock and the bundle is an exact
  prefix of the store.
- The call log drops `context_fingerprint`.

**Breaking: Jev (opt-in)**

- **`typesafe.json` accepts only a pinned release**,
  `<family>-<major>.<minor>.<patch>`. An alias such as `jev-preview` used to
  validate and then fail every answer, because the provider answers with the
  release the alias resolves to; it is now refused as an invalid
  `typesafe.json`, like `jev-latest`. What to do: name a release, such as
  `jev-1.14.0`.
- **The questions KMP asks TypeSafe Jev follow TypeSafe's official guide**
  (skill 0.6.2), site by site, each point measured old form against new form
  on synthetic held-out sets before it shipped
  (`docs/development/jev-evaluation.md`, 2026-11-21). Only stores with a Jev
  opt-in see a difference; with Jev off nothing changes.
  - Choices gate on the chosen option's probability, never on `confidence`
    (partner round, labels, retyping).
  - A companion yes/no question replaces the `none` option: pair typing, the
    partner round, the path step round without a corridor, the pre-write
    direction, lifecycle. Lifecycle (`write-relations.json` with
    `lifecycle: jev`, off by default) reads its companion at 0.5, the line the
    owner chose between three measured options: at the guide's 0.7 it
    withdrew most real supersessions. On fresh synthetic seeds the 0.5 line
    finds 50 of 90 real supersessions with 14 false proposals of 120 (the
    earlier form: 68 and 47). Labels keep their `none` option (the companion
    proposed fewer right values on the held-out set).
  - Relation types, directions and lifecycle readings carry a description in
    `criteria` (a new TypeSafe question variant; every existing request body
    and verdict key is unchanged); directions are named `from_<rel>_to` /
    `to_<rel>_from`; facts offered as options are keyed by their first
    informative words instead of `f17`.
  - Which of two memories was recorded first is computed by KMP and stated
    (`order`), for typing, the pre-write check, the audit and lifecycle.
  - Re-ranking and the doubt band send the question as a named field
    (`{"user_question": …}`) with what a yes and a no mean. Re-ranking keeps a
    passage unless Jev reads no (0.3), ranking an unsettled one below every
    yes.
  - The summary meaning check asks three questions (a value changed, a fact
    added, a negation flipped); an unsettled summary is flagged with its own
    words. Search expansions ask two (belongs, adds a fact), with the single
    0.5 cut they had.
  - Readings use TypeSafe's starting lines (yes at 0.7, no at 0.3) with an
    explicit unsettled row; a late, failed or missing answer is "not judged",
    never a no.
  - Kept as they were, because the guide's form measured worse on the
    held-out set: the focused-wake question and its 0.5 line, the support
    question's criteria (the support question gains `order` and
    `relation_means` only), the labels question, and the step round of a goal
    search over its corridor.

  Each changed site's template version is now 2 (`rerank`, `doubt_band`,
  `curate_review`, `curate_focus`, `write_relations`, `precheck`, `paths`,
  `summaries`, `expansions`), so a Jev-on store re-judges each of these sites
  once and then answers from its verdict book again. The book drops those
  sites' version-1 verdicts the next time the store opens; `wake_focus`,
  `labels` and `cross_language` keep theirs. A judged sample of the repo's
  corpus costs 0.78 M Jev input tokens instead of 0.44 M.
  The judged CI floors in `docs/development/jev-baseline.tsv` only rise
  against 0.27.1 (`missing_typed` 0.8181, `suspect_recall` 0.8750,
  `proposed_hops_right` 0.9473, `write_typed_with_jev` 0.8181,
  `labels_none_kept` 1.0). What to do: nothing; expect each changed site to
  be judged once more, and a higher Jev bill.

**Breaking: Rust API (outside the 1.x promise)**

- `kmp-embedded` drops `ENGINE_ENV`, `parse_engine`,
  `resolve_engine_from_env` and `resolve_engine_for_data_dir_from_env` with
  `KMP_MCP_ENGINE`; use `default_engine_for_data_dir`.
- `kmp-mcp`'s fixture items (`KernelMcpServer::fixture`, `Default`,
  `from_optional_endpoint*`, `FixtureKernelMcpBackend` and
  `KernelMcpBackend::Fixture`) exist only in debug builds and with the
  `eval-hooks` feature. The crash-test driver `embedded_crash_writer` is no
  longer packaged in `kmp-adapter-embedded`.
- `kmp-viewer` drops `kmp_viewer::views::{graph_view, GraphView,
  timeline_view, TimelineView}` with the routes that used them.

**Other changes**

- **A continuation accepts an argument resent with the value its call already
  has.** Beside `continuation`, any argument of the retained call (`about`,
  `actor`, `move`, `page.entries`, …) may be repeated unchanged and is
  ignored: the answer is the continuation's own, byte for byte. A value the
  call does not have is refused under `continuation-alone`, naming the
  argument (`feedback[].field`, code `CONTINUATION_ARGUMENT_DIFFERS`) and
  saying that the original arguments with `page.cursor` start a different
  read. 0.27 refused every argument beside the handle but Wake/Ask's
  `page.repeat_core`, even with the same value.
- **A bidirectional `kmp_trace` takes its one destination as a ref or as a
  list holding only that ref** (`"to": ["ref"]`, as small models send it) and
  answers the list byte for byte as `"to": "ref"`. A call that breaks the
  single-destination shape (two or more refs in `to`, `paths_per_target` above
  1, `as_of`, `interval`, `axis`, another search option) is refused under the
  rule `trace.bidirectional` at the boundary, naming the argument, with the
  fix and `feedback[].rule`. 0.27 refused the one-ref list too, and restated
  the whole shape from deep in the request mapping. A list of one without
  `bidirectional` stays the bounded search it asks for.
- `actor` is optional on `kmp_write_memory`, `kmp_relabel`, `kmp_condense`
  and `kmp_curate` apply. When omitted, the writer is the MCP client's name
  from `initialize` (`clientInfo.name`), or `mcp-client` when the session
  declared none.
- **Reads of a large about are faster, with the same answers.** One about,
  release build, p50 of 7 calls: at 10,000 memories an ask takes about 0.34 s
  (0.27.0: 6.3 s), about 0.46 to 0.48 s with the lexical bridge table
  `kmp-mcp setup` installs; a first wake about 0.65 s (2.1 s) and a rewind
  about 0.15 s (0.6 s). At 100,000 memories an ask takes about 3 s (89.6 s),
  about 5 s with the table, and a wake about 7.5 s (22.9 s). The 0.27.0
  figures were measured without the table. The work changed no answer in the
  call-by-call comparisons on the bench's questions. A wake renders only the
  summary tier of its prose instead of tokenizing the whole about; SQLite no
  longer re-plans a cached statement on every binding; every candidate in the
  lexical sidecar carries its reach, so top-k leaves out what cannot clear
  the floor and fewer asks fall back to reading the whole about. The sidecar
  index moves from `lexical-index-4` to `lexical-index-6`: a sidecar written
  before is emptied and built again on its next ask (about 4 s at 10,000
  memories, about 50 s at 100,000), and a binary that predates it does the
  same to one written after. The store format is unchanged.
- TypeSafe Jev is pinned at `jev-1.14.0` (was `jev-1.13.0`) in the judged
  scorecards, the memory bench, the guide's `typesafe.json` example and the
  test fixtures, and both judged cassettes are re-recorded with it. An
  existing store keeps the model its own `typesafe.json` names until its
  owner edits that file; KMP never rewrites it. The verdict book keys every
  verdict by model, so a store that switches re-judges once and then answers
  from the book again; the old `jev-1.13.0` verdicts stay until `max_bytes`
  evicts them. Measured on the judged corpora (three samples of each model,
  recorded the same day): retrieval and Ask re-ranking unchanged, write-time
  typing and label "none" better, latency and input tokens per request
  unchanged.
- Each judgement a committed write asks of Jev (the partner round, the typing
  and the lifecycle reading of its relation proposals; its search expansions)
  waits at most 3 s; a store with
  `timeout_ms: 60000` could hold a committed write for minutes. A write that
  asks all four waits at most about 12 s. A late judgement is reported as not
  judged, and still lands in the verdict book.
- TypeSafe's 529 (overloaded) is retried like a 429: twice, after
  `Retry-After` or 0.5 s then 1 s, within the caller's deadline.
- With `typesafe.json` and a key, `kmp-mcp doctor` asks TypeSafe whether the
  model the store pins is still served (`GET /v1/models`, the key and no store
  text) and warns when the list names pinned releases and not this one.
  Unreachable reads "not checked", and so does a list of aliases only, which
  is what TypeSafe answers today (`jev-latest`, `jev-preview`): until it lists
  releases, the check cannot see a deprecation.
- An idempotency-key conflict says the key was accepted with different
  content, possibly in another about: keys are global to the store, as the
  `write` card now states.
- The guide cards state the defaults the code applies:
  `kmp_ask.answer_policy` (`evidence_or_unknown`), `source_kind` (`agent`),
  `options.strict` (`true`), `kmp_relabel`'s `options.dry_run` (`false`) and
  a relation's `confidence` (`unknown`).
- A record's clock that is not RFC 3339 is refused at the path the caller
  wrote (`memories[0].valid_until`), not at the compiled ingest's
  `memory.entries[].coordinates[]`.
- `kmp_view_open` with a stale `expected_revision` on the about the view
  already shows says in `unhonored` that the guard was not checked.
- A startup failure names the variable at fault; the "unset
  KMP_MCP_BACKEND" hint appears only when a remote backend was asked for. The
  "run kmp setup" texts name `/kmp:setup` or `kmp-mcp setup`, and
  `kmp-doctor.sh` names the plugin's installer instead of `cargo install`.
- `--help` names `demo --dry-run`, `uninstall --purge|--keep-memory` and
  where the switches are documented, and no longer says `plugin notice`
  leaves the machine unchanged. `KMP_VIEWER_ADDR=off kmp-mcp viewer` says the
  variable turns the viewer off instead of trying to bind an address named
  `off`.
- KMP's own memory (`.kmp/memory.jsonl`, from
  `examples/kmp-project/requests.json`) records the 1.0 decision that a read
  never writes and `kmp_guide` serves the guide from the engine, superseding
  "guide seeded on first read". It is a new event appended to the committed
  history, so existing project stores stay a prefix of it.

### Added

- **Jev as the cross-language judge of `kmp_ask`**, behind its own opt-in
  `ask-cross-language.json` (needs `typesafe.json`; `veto` and `rescue` are
  each off unless named). Jev answers one yes/no question per passage, "Does
  `passage` state the answer to `user_question`?", with both languages stated
  as facts; code holds the truth table (yes at or above the line, no at or
  below 0.3, unsettled between). The veto keeps a citation of an answer that
  stands only on the lexical bridge's translation only on a yes at `keep_at`
  0.7. The rescue asks about up to eight memories the bridge reached in the
  other language for an unanchored UNKNOWN, plus a companion question "can
  `user_question` be answered from `passages`?", and cites the likeliest only
  when both read yes at `rescue_at` 0.9: never `high`, marked `judged_by`
  (`cross_language.v1`), with a summary that says it rests on a judgement. The
  rescue is the one place a memory the bridge reached may be cited, and only
  inside this switch; it never admits an absent anchor. It shares the verdict
  book, the 1.5 s first-page deadline and the failure handling of the doubt
  band (a missing answer is never read as a no), under its own telemetry site
  `cross_language`. On synthetic sets (`jev-1.14.0`, three samples,
  majority), tuning / held-out seeds: cross-language answers right 11 → 28
  and 6 → 29 (EN→ES), 16 → 26 and 7 → 23 (ES→EN); 0 rescues of a wrong
  memory; false answers on Spanish renderings of the stress negatives 6 → 0
  and 13 → 2, on keyword negatives with a stray Spanish word 20 → 8 and
  42 → 16, on matched negatives 2 → 0 and 0 → 0, and 0 on the stress and
  judged negatives with or without it. Without the file the ask is
  byte-identical.
- `tools/list` carries one short description on the arguments agents were
  refused over without the guide: `about` (on `kmp_write_memory` and
  `kmp_wake`), `actor` (on the four writers), `move` (on `kmp_time`), and on
  `kmp_write_memory` `labels`, `memories[].labels`, `memories[].evidence` and
  `continuation`.
- The stdio server answers `ping`. `kmp_curate`'s output schema declares
  `jev` nullable.
- The ChronoLoom header shows which store the viewer serves.

### Removed

- Dead ChronoLoom code: unused `KMP_LOOM` exports (`extent`, `axisTicks`,
  `screenAxisTicks`, `arcStyle`, `withSelector`, `CLOCKS`), unused state and
  viewport helpers, the hidden **Fit** button and CSS that matched nothing.

### Fixed

- **`kmp_ask` with the lexical bridge table no longer answers from a word
  pair inside one language.** The table `kmp-mcp setup` installs is built
  from a multilingual embedding, so besides translations it pairs neighbours
  inside one language (`deadline≈final`, `prefix≈prefer`, `deploy≈job`), and
  the anchored gate and the ⌈2/3⌉ focus of `evidence_or_unknown` counted such
  a pair as stating what the question asked. With the shipped table, 13 of
  360 synthetic questions whose attribute is not stored were answered at
  `high` (none without it), 2 of 64 negatives on a real store were answered,
  and every zero-overlap paraphrase the table answered cited the wrong memory.
  Now a bridged pair counts as stating a concept only when the question and
  the memory are written in two different languages, each read from its
  function words, and never when either word of the pair is a function word
  (`sobre≈about`). An answer the anchored gate gives only because the table
  translated a concept is `medium` at most. A question that leans in no
  language (bare keywords) is no longer translated into an answer; the table
  still ranks the memory it reaches, which arrives in the proof marked
  `reached_by: bridge`. After the fix, with and without the table, 0 of those
  360 questions and 0 of the 64 real-store negatives were answered: a
  measurement on these sets, not a guarantee. Still open, measured on
  synthetic sets: the languages are read from Spanish and English function
  words only, so a question in another language is not translated at all; a
  wrong translation between Spanish and English can still answer, at
  `medium` (6 and 13 of 264 Spanish renderings of the stress negatives, on
  two sets of seeds); one stray Spanish function word makes an English
  keyword question read as Spanish (`la deadline #10132 svc-013`), which can
  then be answered from an English memory (with a stray `de` or `la`, 20 and
  42 of 360 keyword negatives are answered, against 8 and 15 without it).
  Independent of the table, a bare-keyword question can be answered at
  `high` from a literal word it shares with a memory (`status`: those 8 and
  15). Without a table nothing changes. A workspace test asks the stress
  negatives with the shipped table on every CI run.
- `kmp-mcp demo` never writes a project's store. Run inside a git project it
  put `example:kmp-demo` into the project store, so `snapshot create` copied
  it into `.kmp/snapshots/`, and it created an empty `.kmp/memory.jsonl`.
  There it now writes the store a directory outside any project would open
  (the saved selection, else the per-user default), says so (`Not in this
  project's store …`), and tells which session can ask about it.
  `KMP_MCP_DATA_DIR` still decides when set, and `--dry-run` names the same
  destination. `kmp-mcp demo --dry-run` writes nothing: it no longer creates
  the store skeleton or records the store in the machine's index.
- `doctor` and `info` tell a committed bundle ahead of the store from one
  behind it, by comparing events rather than counts. A bundle ahead is
  reported as such and `kmp-mcp export` is never advised for it; before, it
  was called "behind" and following the advice deleted the teammate's memory
  from the bundle.
- When the store and the bundle are different histories, every read carries
  a notice in `warnings` and in its text, and the write refusal, `doctor` and
  `export` name both ways out.
- `uninstall` no longer destroys the memory copy it promised to keep. The
  copy is never written over: a second uninstall of the same path saves under
  a numbered name beside the first. It is read back and verified (digest and
  event count) before anything is removed. An uninstall run from inside a
  directory it would remove is refused before anything is written or removed.
  A store with no events leaves no copy and prints `empty`.
- A `setup` that fails, and `doctor`, no longer delete plugin versions from
  the Claude Code and Codex caches. The engine proof they run now uses a
  throwaway home, so it also stops adding a scratch store to
  `known-stores.jsonl` and taking a lease in the real data home. A serve
  start still collects the versions an earlier update superseded, but keeps
  one that a live session marks `.in_use` (Claude Code) or that a running
  process executes from or was launched from (`KMP_PLUGIN_ROOT`, Linux).
- `doctor` no longer writes to the store. It reads the live memory through
  the read-only opener, so it no longer re-stamps `FORMAT_VERSION`, runs card
  adoption or creates a missing database. SQLite may still create empty
  `-wal`/`-shm` files beside the database.
- `doctor` opens the database read-only and runs SQLite's `quick_check`
  before it calls the memory usable. A database replaced by other bytes or
  cut short is now a FAIL in a new `Database` section, not "Usable". One
  cause gives one failure: a database lost beside proof of memory is the
  Memory section's FAIL alone.
- `doctor` run by an engine older than the installed plugin no longer calls a
  healthy host "Not usable" or advises `kmp-mcp update`. When the plugin and
  its engine report the same newer release, it warns that this doctor is
  older and names the installed engine's own `doctor`.
- `kmp-mcp doctor` reports a second MCP owner. It reads the same files as the
  `kmp-mcp uninstall` preview: a hand-written `[mcp_servers.kmp]` in Codex's
  `config.toml` (or `claude mcp add kmp`) beside an installed plugin is
  `warn  <host>: a second MCP owner is wired by hand beside the plugin`, and a
  retired `kernel-memory` registration is reported wherever it is; both name
  the edit that removes them. Doctor used to read only the host's inventory
  and the first server named `kmp`. Both verbs now read Codex's configuration
  from `$CODEX_HOME` (default `~/.codex`); `uninstall` read `$HOME/.codex`
  whatever `CODEX_HOME` said.
- Hermes on PATH with no MCP server configured no longer breaks `setup`,
  `update` and `doctor`. Empty or null output means KMP is not registered
  there. A host whose inventory cannot be read is reported for that host
  alone: `doctor` fails that host and still diagnoses the others, and a
  `setup` or `update` that names no host skips it with the reason. Naming it
  explicitly still fails.
- `setup` says "completed" only after the result is on disk. A Claude Code or
  Codex plugin whose directory holds no manifest is reinstalled rather than
  kept as "unchanged", and fails if it is still empty. Hermes and Pi must hold
  every `kmp-*` skill of the plugin tree. That tree is now also found in the
  Claude Code and Codex caches of the release, and through `KMP_PLUGIN_ROOT`,
  not only beside a development build. With no tree on the machine,
  `setup --hermes` and `setup --pi` fail and say where they looked. `doctor`
  reports both cases.
- A stale plugin's bootstrap script no longer downgrades the shared engine.
  When the installed `kmp-mcp` is newer than the plugin's release, the script
  runs that engine for its own release and downloads nothing.
- Stores opened at the same moment no longer go missing from
  `known-stores.jsonl`. Rewrites of the note take a lock
  (`store-leases/known-stores.lock`, removed with the lease directory by a
  full `uninstall`), and a note that cannot be read is never rewritten from
  nothing.
- `scripts/install/install.sh` ends with `kmp-mcp setup` and `kmp-mcp doctor`
  instead of the retired standalone wiring (`claude mcp add kmp`,
  `[mcp_servers.kmp]`).
- A request that panics answers a JSON-RPC error (`-32603`) and the session
  goes on; `"page": 1` on `kmp_time` or `kmp_inspect` used to end the stdio
  server with exit 101.
- A format-1 or format-2 store says what it is and what to do: the refusal
  names it (a redb store written by KMP 0.3.x or earlier; a SQLite store with
  the old label identity, written by 0.2.0 to 0.14.x), says no migration
  exists and that its releases' bundles are refused too, and asks to keep the
  directory and give this engine another store. It said "This redesign
  requires a fresh store", and `doctor` listed `engine on disk: sqlite`
  beneath it.
- `kmp-mcp import <file>` into a store that holds memory names the way
  forward: it says the store "already holds 1 event", and that
  `kmp-mcp import --from <file> --about <about>` brings exact abouts into it
  while a new `KMP_MCP_DATA_DIR` takes the whole bundle. It used to say
  "merging bundles is not supported" and "1 events".
  `import --from <store> --about <missing>` says the source holds no such
  about instead of "cannot export missing about".
- A missing TypeSafe key names the file that was looked for
  (`$XDG_CONFIG_HOME/typesafe.env`, else `~/.config/typesafe.env`) instead of
  always `~/.config/typesafe.env`. An incomplete `typesafe.json` or a
  `rerank.json` holding `{}` is rejected naming the field it lacks
  (``invalid TypeSafe configuration: missing field `endpoint` …``).
  `ask-cross-language.json`, `ask-judge.json`, `wake-focus.json`,
  `write-expansions.json` and `semantic-retrieval.json` follow the same rule
  (``invalid ask cross-language configuration: unknown field `vetoo`, expected
  one of …``).
- Top-level `kmp-mcp --help` indents every description under one column,
  including those on the line after a long usage (a string continuation had
  eaten their indent), and `doctor` with `KMP_MCP_BACKEND=grpc` and no
  endpoint says `set KMP_KERNEL_GRPC_ENDPOINT, or unset …` without a stray
  space before the comma.
- The test suites and `kmp-release guide assets` no longer reach the
  developer's own KMP home. Every `kmp-mcp` a test spawns runs in a throwaway
  home with `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `HERMES_HOME`,
  `PI_CODING_AGENT_DIR`, `XDG_CACHE_HOME`, `XDG_STATE_HOME` and the store and
  engine selectors removed, so `cargo test` no longer prunes the real Claude
  Code and Codex plugin caches nor writes into `known-stores.jsonl`. The guide
  engine that `kmp-release` runs gets its own `HOME` beside the store it is
  pointed at.
- The viewer's refusal of a non-loopback address states the rule it applies:
  it binds a loopback address, any of 127.0.0.0/8 (such as `127.0.0.1`) or
  `[::1]`. It said "only binds 127.0.0.1 or [::1]" while `127.0.0.2:7420` was
  accepted.
- The viewer runs one projection read at a time, and a read whose browser
  abandoned it (the page now aborts superseded reads) leaves the queue. Eight
  overlapping reads on a 20,000-entry about no longer hold eight copies of the
  about at once.
- Viewer parameters that are not numbers (`/api/trace` `entries`, `cursor`;
  `/api/view` `since`) and projection times the calendar cannot place
  (`0000-00-00T00:00:00Z`) are refused with `400` instead of being ignored.
  An unknown about in `/api/projection` is named as an about.
  `/api/projection` sends the placeholder snapshot hash as `null`, like the
  other viewer answers.
- A memory whose kind is `constructor`, `toString` or `__proto__` no longer
  breaks the ChronoLoom scene: every lookup keyed by stored text checks its
  own keys.
- ChronoLoom without WebGL no longer hangs on "Joining the view…": the stage
  says the 3D scene cannot start, and layers, labels, search, the time window
  and memory detail load and work.
- ChronoLoom keeps a state message (no renderer, an empty store, a partial
  read, a lost connection) in the status bar until the state changes; only
  one-off errors fade. A tab whose session ended (any `401`) stops polling and
  says to open the new link.
- Above 65,536 entries per about the oldest entries are reachable again: a
  visual projection reports its source (`source.total`, `source.read`,
  `source.earliest`, also when the read left the earliest entry out), "All
  time" spans it, and the status bar says "Showing the newest 65,536 of N"
  for as long as a window is cut.
- ChronoLoom's window shortcuts ignore Ctrl, Alt and Meta combinations and
  keys inside an open dialog, so Ctrl+F, Ctrl+plus/minus and Alt+left no
  longer move the time window.
- ChronoLoom's search says it reads the memories the window has loaded (and
  that grouped levels load none), and Enter frames its hits as the README
  promised.
- `THIRD_PARTY_NOTICES.md` lists the vendored three.js 0.180.0 (it named
  pixi.js 8.19.0, which no longer ships) and carries the MIT license text,
  which the MCPB package ships with it.

### Security

- The viewer's accept loop survives accept errors, serves at most 64
  connections at once and gives a silent socket 5 s to send its request head
  (`408` after that). Idle sockets no longer switch the viewer off for the
  rest of the session.
- `POST /api/view/*` refuses requests whose `Origin` is not the viewer's own
  or whose `Sec-Fetch-Site` names another site (`403`); a client that sends
  neither still needs the session cookie. At most 64 views stay open; a new
  one forgets the least recently touched.
- The session cookie is named after the viewer's port, carries
  `Max-Age=86400` and is renewed by every authenticated answer, so cookies of
  ended sessions no longer pile up until every request is refused with `431`.
- Every viewer answer adds `frame-ancestors 'none'; base-uri 'none';
  form-action 'none'` to its CSP, plus `X-Frame-Options: DENY`,
  `Cross-Origin-Resource-Policy: same-origin` and
  `Cross-Origin-Opener-Policy: same-origin`.
- The Host check refuses `[::1]` followed by anything but a port, and accepts
  the loopback address the viewer is bound to, so
  `kmp-mcp viewer 127.0.0.2:7420` answers its own link.

### Documentation

- New pages for 1.0: [stability and support](docs/stability.md) (what 1.x
  promises, what is experimental, deprecation, the support window),
  [upgrading from 0.27](docs/upgrading.md), [install](docs/install.md) (hosts
  and platforms), [concepts](docs/concepts.md), the
  [CLI reference](docs/embedded/cli.md), [store format](docs/embedded/store-format.md),
  [security and privacy](docs/security-privacy.md) and
  [troubleshooting](docs/troubleshooting.md). The configuration reference
  lists the thirteen optional files beside the store and the user config
  file.
- Dated development and architecture records move to `docs/archive/`, with an
  index; the three executed Jev implementation plans and
  `docs/documentation-inventory.tsv` are deleted. The agent-surface procedure
  and the remaining Spanish notes are in English.
- Generated test evidence under `artifacts/` is no longer tracked (957
  files); documents cite it at the `v0.27.0` tag.
  `scripts/performance/proof_batch_physical_run.py` (a required `PATCH_DIR`
  argument) and `scripts/performance/sqlite_clients.py --checkpoint-only`
  (a required `--clients-input`) take their inputs, restored from that tag, as
  explicit arguments; without them each refuses before creating anything and
  names the `v0.27.0` path to restore them from.
- Shipped guide text: the `guide` verb lesson no longer says a read seeds the
  stored guide, the `errors` topic says a refusal ends with a `Help:` line
  instead of offering `structuredContent.help`, and the `repository` topic
  names `import --from`. The memory store selection order is stated correctly
  in the shipped guide and the plugin README: environment, project root,
  saved selection, user default. The `kmp-setup` skill describes every host,
  and `/kmp:setup` hints `--hermes` and `--pi`.

## [0.27.1] - 2026-11-20

### Changed

- **Behaviour change:** a label coordinate with no time on the selected clock
  now stands where its entry stands on that clock. Labels written without a
  clock (raw `kmp_ingest`, the shipped `kmp-mcp demo` packet) were invisible
  on `occurred` and `observed`: a label selector returned nothing and
  ChronoLoom counted every such label `0/7`, so clicking one emptied the
  scene. `kmp_time`, `kmp_trace`, `kmp_ask`'s temporal admission and the
  ChronoLoom projection (`in_range`) now read such a label at its entry's
  earliest instant on the clock, on the scan path and the cached index alike;
  its coordinate appears in the entry's `coordinates`. A label dated on the
  clock (a relabel, a later catalogue) keeps its own time and the as-of rule;
  an entry with no position on the clock still gains none; validity is never
  inherited. Memories written with `kmp_write_memory` are unaffected: their
  label coordinates already carry the clocks.

### Fixed
- Undated labels now inherit their entry's clock (#929).

## [0.27.0] - 2026-11-19

### Security

- Unmaintained and yanked dependencies flagged by RustSec are gone from the
  lockfile:
  - `hyper` 1.12 drops the unmaintained `pin-utils`,
    and `chacha20` 0.10.2 replaces a yanked release.
  - `serde_yaml` (and its `unsafe-libyaml`) is replaced by `serde-saphyr`
    2.2. The Hermes MCP config reader in `kmp-mcp` keeps the YAML 1.2 core
    reading it had: only `true`/`false` are booleans, numbers with leading
    zeros or underscores stay strings, `<<` is an ordinary key and a
    repeated key keeps its last value.
  - The Valkey adapter reads TLS PEM files with `rustls-pki-types` instead
    of `rustls-pemfile`.
  - `tonic` and `tonic-build` move to 0.13.1 (`tls-aws-lc`, matching the
    aws-lc-rs provider the server installs); `prost` stays on 0.13.
  - `neo4rs` moves to 0.9.0-rc.11, which drops `backoff`, `instant`,
    `paste`, `rustls-pemfile`, `rustls-native-certs` 0.7 and
    `chrono-tz-build`. Since 0.9 the driver no longer retries a failed
    connection attempt, so the Neo4j adapter now retries a query whose
    connection fails (doubling waits from 250 ms, capped at 8 s, for up to
    60 s), as 0.8 did inside the driver; errors the server answers are not
    retried.
- The container integration suites no longer use `testcontainers`, whose
  `astral-tokio-tar` is unmaintained with no fixed release. `kmp-testkit`
  now starts the test containers through the `docker` CLI (or `podman` when
  Docker is absent; `KMP_CONTAINER_CLI` overrides the choice), with the same
  images, wait conditions, published ports, copied TLS material and removal
  on drop.
- `deny.toml` accepts the two remaining `chrono` / `chrono-tz` unmaintained
  advisories (RUSTSEC-2026-0543, RUSTSEC-2026-0555): both come only from
  `neo4rs`, and no `neo4rs` release drops `chrono` yet.

## [0.26.2] - 2026-11-19

### Security

- `rusqlite` moves to 0.41.1, bringing the bundled SQLite of
  `libsqlite3-sys` 0.39.1 (SQLite 3.54), which closes CVE-2026-119375
  (RUSTSEC-2026-0459) in the embedded store: a crafted database and `-wal`
  pair could return uninitialized page-cache memory.
- `rustls-webpki` 0.103.17 and `webpki-roots` 1.0.12 close CVE-2026-111943
  (RUSTSEC-2026-0381, RUSTSEC-2026-0382): distrusted emSign intermediates.
- `h2` 0.4.20 closes RUSTSEC-2026-0258 (unbounded empty DATA frames).
- `tokio` 1.54.1 and `rustix` 1.1.6 close the unsound advisories
  RUSTSEC-2026-0386 and RUSTSEC-2026-0486.

## [0.26.1] - 2026-11-17

### Fixed

- A write switch of the wrong type is refused instead of read as its
  default. `kmp_write_memory` with `options.dry_run: "true"` (or `1`, or
  `null`) used to commit the memory the caller meant only to preview. Now
  `options.dry_run` and `options.strict` must be JSON booleans on every write
  shape — `memories`, `search_summaries` and `relations` — and in
  `kmp_relabel`; the refusal names the field (`INVALID_TYPE`) and nothing is
  written. `options` itself must be an object. Every boolean the write tools
  declare (`kmp_ingest`, `kmp_relabel`, `kmp_condense`, `kmp_curate` and the
  writer) is checked by type before the tool runs, so `kmp_relabel`
  `options.dry_run: "true"` no longer relabels and `kmp_curate`
  `accepted[].reverse: "true"` is no longer read as `false`; `kmp_guide`
  `fold` is checked the same way. Reads are unchanged.

## [0.26.0] - 2026-11-08

### Changed

- A fresh store gets its guide on the first guide read. `kmp_guide`, and an
  inspect of a guide node, seed both installed guides from the assets that
  match the engine — the plugin root the launcher names in `KMP_PLUGIN_ROOT`,
  the plugin a bundled engine lives in, or the Claude or Codex plugin cache
  for this version — once per session, through the ordinary `kmp_ingest`
  with the guide's own idempotency keys, and read again. Setup and update
  still write no memory, and a shared gRPC kernel keeps the explicit sync.
  `GUIDE_UNAVAILABLE` now names where the session looked in `searched`
  before asking for `kmp-mcp guide sync`. Both launchers export
  `KMP_PLUGIN_ROOT`. Installing KMP is install, setup and one restart; the
  `/kmp:guide` step is for opening the human guide and for an explicit
  refresh.
- The public overview block, and the first screen of the repository README,
  are written for someone who has never seen KMP: the problem, the local
  binary, two questions to ask, and how to see it in two minutes. The
  language section moved to `docs/embedded/languages.md`; the deep sections
  follow the install, not precede it.
- Every storefront opens with the same tagline, the workspace `description`
  in `Cargo.toml`: the `kmp-mcp` crate, the Codex plugin interface and the
  ChatGPT app submission now say it, and `scripts/release.sh preflight`
  fails when any manifest drifts (`tagline sources`).
- The crate publish chain waits until each published version is visible in
  the crates.io index before publishing the crates that depend on it. The
  0.25.0 publication failed because `cargo publish -p kmp-mcp` could not
  resolve `kmp-domain 0.25.0` two minutes after it was uploaded, which left
  crates.io at 0.24.0 and the MCP Registry waiting. A chain that stops
  halfway is resumed by dispatching `publish-distribution.yml` on the tag
  with `resume_crates` set to that version.
- The repository's own memory, `.kmp/memory.jsonl`, is a bundle this engine
  reads again (format 3): seventeen decisions, constraints and observations
  behind KMP, each naming its source, authored in
  `examples/kmp-project/requests.json`. The previous bundle was format 2,
  which no shipped binary has read since 0.6.

### Added

- `kmp-mcp demo [--no-viewer] [--dry-run]` writes a worked example — a
  checkout service, an incident, the decision that replaced an earlier one
  and the measurement that verified it — under `example:kmp-demo` into the
  store that resolves here, opens ChronoLoom on it and prints four questions
  to ask the agent. It is idempotent, and the example, like the guides,
  never enters a project's committed bundle.
- `examples/`: real memories to load and ask about, each with the packets
  that wrote it, its exported bundle and a README. `scripts/examples/refresh.sh`
  regenerates every bundle, and the `example_bundles` test imports each one
  into an empty store.
- `scripts/release/storefronts.sh` compares GitHub Releases, crates.io, the
  MCP Registry and the `marketplace` branch for one version and exits
  non-zero when any of them lags; `storefronts.yml` runs it after every
  published release, once a day and on request.
- `docs/development/distribution-channels.md`: every channel KMP is listed
  on, what it reads from the tree, how it updates, and the submissions that
  are still done by hand, with the one blurb to use everywhere.

### Security

- `rustls` moves to 0.23.46, which closes GHSA-c8m5-c952-6cm4,
  GHSA-h2v8-394m-p7vv, GHSA-w44r-93j7-qv28 and GHSA-vp88-798v-h67f in the
  shipped engine.
- `zip` moves to 9.4.2, which closes GHSA-m665-v7pm-7grj. Only the
  `kmp-release` tool links it, and it only writes the MCPB archive, so no
  published engine was exposed.

## [0.25.0] - 2026-10-04

### Changed

- Every embedded MCP session names its store (#903): the `initialize`
  instructions end with `Memory store: <path> (chosen by <rule>)`, and every
  `kmp_wake` result carries `store: {path, rule}`. A `not found` wake starts
  its text with the store too, because "nothing here" means nothing without
  "here". The optional wake `outputSchema` declares the field; the default
  `tools/list` is unchanged.
- **Breaking:** store selection now runs `KMP_MCP_DATA_DIR`, then the nearest
  project, then the saved selection, then the per-user default (#903). A saved
  `memory_store` is one value for the whole machine and used to beat project
  discovery, which sent every repository on the machine to the one store it
  named. It now applies only where no project is found. A directory that
  already holds a `.kernel/` store counts as a project root even without git,
  and a git worktree opens its main checkout's store while keeping its own
  `.kmp/memory.jsonl` bundle (`chosen by: worktree`). Inside a project, a
  broken saved selection is reported as unused instead of blocking startup.
- Pi host detection recognizes the `pi-runtime` package
  (github.com/underpass-ai/pi-runtime), which carries KMP's MCP connection
  into Pi. Local path sources in Pi's `settings.json` are
  now matched robustly: when `<path>/package.json` exists and its `name` is
  `pi-runtime`, that is a match regardless of the directory's own name;
  otherwise detection falls back to the directory basename rule as before.
- **Breaking:** `tools/list` no longer carries parameter descriptions. The
  advertised input schemas keep types, enums, bounds, defaults and required
  fields; every tool keeps its one-line description, which now names the
  `kmp_guide` topic that explains its arguments. That topic's card returns
  them as `card.parameters` (`path: description`, one line per argument),
  projected at serve time from the same contract the server validates
  against, so the two cannot drift. A host or agent that relied on the
  schema prose must open the topic. A session starts with 12,649 reference
  tokens instead of 24,426 (o200k_base, −48 %; `tools/list` 23,961 → 12,178);
  the eleven native journeys still pass the evidence oracle (#850).

### Added

- `kmp-mcp memories` lists every store the machine knows in one place
  (#903): path, how it is reached (`env`, `project`, `worktree`, `saved`,
  `user`, `user fallback` or `unreachable`, decided by the real resolver
  rather than guessed from where the path lives), format, size, last
  opening, last write, and every about inside with its event count.
  `--json` prints the same inventory for machines. Stores are read through a
  read-only SQLite connection — immutable when the store is at rest — so the
  inventory takes no lease, migrates nothing and leaves no `-wal`/`-shm`
  behind; a format this engine cannot read is listed with its format and
  never opened. `kmp-mcp memories register <absolute-path>` adds an existing
  store directory to the index by hand and refuses relative paths, `~` and
  directories without `FORMAT_VERSION`. The Memories section of `info` and
  `doctor` shows the same reach labels and each store's top eight abouts
  (guide abouts folded into a count).
- `kmp-mcp import --from <store-dir|bundle-file> --about <about>...` brings
  exact abouts of another workspace's memory into the store `kmp-mcp`
  resolves here, without replacing what it already holds (#903). `--about`
  is required, repeatable and matched exactly; an about the source lacks is
  refused before anything is written. A source store is opened with
  read-only SQLite connections (never stamped, migrated or adopted, no
  writer lock), a bundle file is verified like any import. Per `(about,
  role)` event stream: absent here → imported; same revisions and content
  hashes → unchanged; an exact prefix here → extended with only the missing
  tail, on the revisions the source recorded, as a live write would append
  it. A diverging revision or hash, a destination ahead of the source, an
  idempotency key that already answers for another write here, or a
  relation to a node neither the imported abouts nor this store hold is
  refused for the whole request, naming the about and the first diverging
  revision. Validation, append and projections run in one SQLite write
  transaction, so a refusal writes nothing and a second run reports every
  about `unchanged`. Plain `kmp-mcp import [file]` still replays a bundle
  into an empty store.
- The Pi coding agent is a fourth native host: `setup|update --pi` converges
  it and `doctor` inventories it as a peer. Pi has no native MCP, so the
  registration evidence is the `pi-runtime` package in Pi's `settings.json`
  (home resolved like Pi: `$PI_CODING_AGENT_DIR`, else `~/.pi/agent`);
  installing it belongs to `underpass setup`. `setup --pi` fails without a
  registered, enabled package and says so; a `setup` or `update` that names
  no host never fails because of Pi and reports it as `skipped` with a `warning` instead.
  Skills are mirrored only when `kmp-mcp` runs from a source checkout;
  released binaries only verify the registration, the same limitation as
  Hermes. The setup and update help now name `--hermes` and `--pi`, and the
  Hermes docs use the real `--hermes` flag instead of the non-existent
  `--host hermes`.
- `info` and `doctor` show a Store config section with effective settings,
  rejected optional files, defaults used after a warning and absent files.

### Fixed

- Every command that opens a store — `export`, `import`, `document`,
  `snapshot create`, `consolidation`, `summaries`, `viewer` and `serve` —
  now remembers it in `known-stores.jsonl`, through one shared resolution
  path, so a project store that was only exported or browsed is no longer
  invisible from other directories (#903). The index is now rewritten by
  rename instead of truncated in place, so concurrent commands can no longer
  read a half-written note and drop every other remembered store.
- Store inventory recognizes the engine’s current format-4 SQLite stores
  instead of classifying them using the retired format-2 marker.

### Documentation

- Refresh the public overview, host setup, retrieval configuration and
  diagnostic guidance; distinguish default local retrieval from opt-in
  model integrations.

## [0.24.0] - 2026-09-27

### Added

- `kmp_write_memory` accepts `search_expansions` per memory (P15,
  Doc2Query--): up to six questions, paraphrases or other-language keys a
  later reader may ask with. On a store with `write-expansions.json` beside
  `typesafe.json`, each passes a deterministic lint and a Jev yes/no through
  the verdict book at 0.5 before it is stored; nothing is stored unjudged.
  Ask searches them as their own field and rescues a memory reached only
  through them outside the answer core, `reached_by: expansion`, citing its
  own text. Off without the file. Measured in three samples: synth 10^3
  paraphrase and cross-language recall@10 from 0/24 to 7/24 (all
  cross-language; 0/12 zero-overlap paraphrases), `paraphrase-gap` reached,
  no answer or false answer changed on B-real, the hard negatives (seeds 7,
  11, 13) or synth; 500–900 Jev input tokens per memory written.
- A lexical index beside the store, in shadow (`lexical-index.sqlite3`,
  DESIGN L6 option a): each about's candidates with their term counts,
  postings in blocks of 128, document frequencies and totals, built on the
  about's first ask and followed after every write and before every ask from
  the store's event log, whoever wrote it. Asks do not read it yet: each ask
  compares it with its ranker and logs `kmp_lexical_shadow`. Measured with 0
  differences on the frozen real store, synth 10^3/10^4/10^5, the judged
  retrieval corpus and FactConsolidation/LongMemEval. It indexes a memory's
  judged search expansions as their own field, as the ranker reads them
  (index version `lexical-index-2`). **Off by default**:
  `KMP_LEXICAL_INDEX=shadow` opens it; in shadow it costs about 5 % per ask
  and a build on each about's first ask (31 s at 10^5 entries).
- `kmp_ask` answers from the lexical index (P13, DESIGN L6), **on by
  default** (`KMP_LEXICAL_INDEX=off` closes it, `shadow` only compares,
  `verify` answers both ways and logs whether they agree). An ask of one
  about at the frontier, with no dimensions and no semantic retrieval,
  re-ranking or doubt band, reads only the memories its postings reach (the
  question's words, their associations in the memory, the words the lexical
  bridge finds in the about's vocabulary) and their two-hop neighbourhood, and
  ranks them against the whole about as the index holds it. Responses are
  byte-identical to reading the whole about on every corpus measured
  (1,047 asks on the frozen real store, with and without the machine's bridge; synth 10^3/10^4/10^5; the judged retrieval corpus; FactConsolidation 32k; LongMemEval-S); an ask whose words reach more than 35 % of the about, or of any
  other kind, reads the about as before. Ask p50 197 → 177 ms on the real
  store, 2.8 → 1.6 s at 10^4, 28 → 17 s at 10^5 (p95 unchanged: the asks it
  does not answer); the first ask of an about builds its index (0.36 s at 10^3,
  31 s at 10^5 entries). Abouts with fewer than 2,250 entries are never
  indexed (their build costs more than their asks save; measured), and both
  limits are per store in `lexical-index.json`
  (`{"max_candidate_share_percent":35,"min_about_entries":2250}`).

- MaxScore against the eligibility floor (P14, DESIGN L6), **on by
  default** (`KMP_LEXICAL_MAXSCORE=off` turns it off): an ask the lexical
  index answers leaves unread every candidate no reading of the question lets
  clear the floor and that carries no association or bridged word, and the
  35 % cost bound applies to what is left. Byte-identical answers by
  construction (the bound is `Σ idf·tf < floor`, sound for both readings,
  every form of the question and the bridge); not pruned when the gate
  requires an anchor. Implemented without a bench campaign: **not measured at
  scale** (Tirso's decision). `kmp_lexical_answer`/`kmp_lexical_verify` log
  `reached` beside `candidates`.
- Two measured variants in `ask-gate.json`, both off: `"attribute_check":
  true` holds an unanchored `high` to a citation that states the attribute
  the question asks for (`¿quién aprobó …?` → *aprobó*), else `medium`
  (finding `breal-997250f158ea`); `"expansion_rescue_focus": false` lets P15's
  expansion rescue skip the ⌈2/3⌉ focus.

- Calibrated confidence for `kmp_ask`, off by default (P16). A store opts in
  with `"confidence_calibration": "shipped"` in `ask-gate.json` (or an inline
  table, to measure a candidate). The table is versioned data,
  `crates/kmp-proto-mapping/language/confidence_calibration.json`: rules over
  integer counts and flags (branch, matched and missed question concepts,
  cited count, enumerative, negated anchor) that only move `high` to `medium`.
  It is off because `high` does not certify. On `breal-ext`, 170 real-style
  questions labeled by two models with Jev deciding their disagreements (no
  human label), `high` is right in 76 of 90 answers (lower bound 0.784,
  one-sided Clopper-Pearson, δ 0.1): 38/44 anchored, 38/46 without anchors,
  none bridged. The shipped v1 rules, chosen on half of the questions, demote
  `high` on enumerative questions and when the best memory misses more than
  one question concept: 19 of 20 `high` right (lower bound 0.819; 7 of 8 on
  the held-out half), `medium` 95 of 140. Certifying needs 45 right with no
  error. With the flag off every answer is byte for byte the same; with it
  on, only `proof.confidence` changes, plus two characters of a core text cut
  at the byte budget in 4 of 170 answers.
- Declared lifecycle in `kmp_ask` (P7). `LifecycleChain` walks `supersedes`,
  `corrects` and `updates_state` both ways from a memory, at most 32 hops
  and 256 memories a side, cutting cycles and reporting forks in
  `(occurred, id)` order; the embedded store answers each hop from its
  `relations_*_by_kind` index (`LifecycleChainReader`), one typed range per
  relation, so a chain of depth D costs O(D·log N). When a question matches
  a replaced memory, the standing head of its chain now comes back in
  `proof.evidence` marked `reached_by: lifecycle` (`reached_from`,
  `reached_via`), outside the answer core and at most three; a replaced
  memory never comes back as current. A question about history (a word of
  the lifecycle family, `historial`, `antes`, `timeline`…, or `as_of` /
  `interval`) gets the chain instead, at most eight members, each with
  `lifecycle_state` `current` or `replaced`. Under the anchored gate a walk
  starts only from a memory that names an anchor, and the head of one that
  did stays in a PARTIAL or UNKNOWN proof. The rescued memory's relations
  stay out of `proof.path`, so nothing every page repeats grows. A bundle
  with no lifecycle relation answers byte for byte as before. Measured
  against P1–P6: B-real, hard negatives and guards unchanged in quality (6
  of 124 journeys gain one lifecycle item, the core and every status
  unchanged; +19 tokens per journey), synth-v1 10^3 byte for byte, the
  judged retrieval and Jev corpora unchanged, ask latency unchanged (B-real
  first page p50 177 ms both). `{"successor_core": true}` in `ask-gate.json`
  is a measured variant, off by default: under the gate, a question about
  now may cite that head for the anchor its predecessor named
  (`anchor_via: supersedes`).
  A lifecycle item is expansion like any other rescue: an answered first
  page carries it if it fits and otherwise counts it in
  `projection.more_on_request` (on FactConsolidation-6k declared, 58 of the
  217 rescued items reach the default first page; none of them comes from a
  cited memory).
- Doubt band for `kmp_ask` (P10, DESIGN L4 4f), opt-in per store with an
  `ask-judge.json` beside it and a store already on TypeSafe Jev. An ask
  enters the band when no anchor it names is absent and it is UNKNOWN
  without an anchor while a `best_effort` reading would cite something,
  `attribute_not_found` or PARTIAL under an anchor, or answered with a
  first citation leading the second by less than `margin_tenths` (default
  20) tenths of a BM25 point. At most eight admitted passages go to Jev in
  one batch through the verdict book, with a 1.5 s deadline; past it the
  deterministic answer stands and the verdict is kept for the next ask.
  B1 (veto, `veto_at` 0.9): a cited memory Jev finds unlikely to answer
  leaves the core and stays in `proof.evidence` marked `judged_out`,
  `judged_permille` and `judged_template`. On the validation corpora (B-real
  and the negatives of seeds 11 and 13, thresholds fixed on development
  only) B1 removed 7 false answers and lost no useful one (p = 0.016). B2
  (promotion, `judged_by`, never `high` confidence) is measured but off
  (`"promote": false`): n = 31 is below the n ≥ 100 it needs. The four-grade
  `"question": "score"` is an experiment that did not beat yes/no. With the
  band on, an ask is a function of the store and the verdict book; a book
  hit adds about 100–190 ms to the ask.
- Margin gate on Ask re-ranking (DESIGN L4 4c): an Ask whose first lexical
  candidate leads the second by at least `margin_tenths` tenths of a content
  BM25 point (`rerank.json`, default 0, `null` turns it off), with `High`
  confidence, sends no judgement. On three recorded samples every re-ranked
  metric held, the 35 retrieval cases judged 9 asks instead of 35 (13.6k →
  3.8k Jev tokens) and the 16 trap asks 14 (`jev-evaluation.md`).
- `write-relations.json` `lifecycle` (`rule` or `jev`, off by default): a
  focused review also proposes, as `supersedes`, the current facts of the
  same entry kind that name the new fact's principal anchor; under `jev`
  Jev reads each pair first and withdraws the novel ones. Measured and left
  off: 0 of 68 proposed pairs were replacements on the judged corpora, and
  on FactConsolidation the rule finds about 1% of the declared ones.
- Verdict book for TypeSafe Jev (P5): every judged question is kept, by a
  key of hashes (model, template, type, instructions, options, the texts of
  the state), as Q16 probabilities in `judgements.sqlite3` beside the store.
  A repeated ask re-rank, focused wake, curate review or path search sends
  no request and reads the same answer, in this process or the next: Jev is
  frozen per key, the first verdict wins for every process on the store.
  Created only with a working `typesafe.json`; local to the machine, never
  in `kmp:save`, deletable; `judgement-book.json` sizes it (`max_bytes`,
  default 64 MiB, least recently used out first) or turns it off
  (`{"mode":"off"}`). Telemetry reports `source: book_hit`.
- Jev calls in flight are shared: identical concurrent judgements ask once,
  batches go out four at a time, and the first page of an ask re-rank (1.5 s)
  or a focused wake (3 s) degrades, warned, to the ordinary read past its
  deadline while the judgement finishes into the book
  (`KMP_JUDGEMENT_DEADLINES=off` lifts the deadlines). Curate usage reports
  `elapsed_ms`.
- Anchored ask gate, chosen per store with `ask-gate.json` beside it
  (`{"mode":"anchored","partial":true}`; the default since this release, see
  Changed). Under `evidence_or_unknown` and `show_conflicts`, a question that names an identifier (`C6.4`, `#188`,
  `v0.7.0`) is answered only from memories that name its rarest required
  anchor and none it excludes (`excluding C7`), and only when what it asks
  stands beside that anchor. An anchor no memory of the selection names is
  `unknown_reason: anchor_absent_in_selection`; an attribute no cited memory
  states is `attribute_not_found`; an enumerative question answered in part
  is `answer_status: partial`, `proof.missing` naming the rest, confidence at
  most medium. `AskResponse.answer_status` and `unknown_reason` are additive
  and set only under the gate; a store that opts out answers as v0.23.0
  did. The words the question contract reads live in
  `kmp-proto-mapping/language/question_contract.json` and the `facet:*`
  families of `question_families.json`.
- Under the anchored gate an identifier is read the same however it is
  spelled: a guide word binds the number after it (`corte 10`, `cut 10` and
  `C10` are `c10`; `ADR 18` and `ADR-018` are `adr18`; `issue 185` and
  `PR 185` are `#185`), in the question and in the memories it is compared
  with (`identifier_aliases` in `question_contract.json`). A memory a writer
  declared `same_entity_as` one that names the anchor may be cited for it,
  marked `anchor_via: same_entity_as` and `anchor_from`. A memory leaves the
  core for an excluded anchor only when that is its only anchor; the words a
  question excludes no longer count toward the ⌈2/3⌉ rule. `proof.missing`
  names what was not found in the reader's own words, accents included.
  An enumerative question that found none of what it asked is UNKNOWN, not
  PARTIAL. `ask-gate.json` also accepts `{"mode":"off"}`, and
  `AskGate::STORE_DEFAULT` is the one switch that decides the default.
- The anchored gate reads a memory's content and nothing else: its text
  and its search summary. Whether a memory names the anchor (and the
  anchor's document frequency, the core, the `same_entity_as` rescue) and
  whether it states what the question asked of it no longer read its
  source, refs (`entry:success_path:…`), entry kind or other metadata;
  entry kinds still break ties between facets. A question word the stemmer
  carries onto a concept-table word by more than an inflection is compared
  as that stem and not through the table: `correctness` no longer matches
  `correction`, while `fixes` still matches `fixed` (`inflectional_endings`
  in `question_contract.json`).
- What the anchored gate does not answer whole carries a proof its size.
  A PARTIAL or gated UNKNOWN keeps in `proof.evidence` only the memories
  that name one of the question's anchors (in their content, or by a
  declared `same_entity_as`); a PARTIAL's `proof.path` keeps the relations
  incident to what it cites and, of the rest of its proof, only
  supersessions and conflicts; and under the gate `proof.missing` names each
  thing once (the withheld sources were one per withheld entry). An
  ANSWERED reading keeps its whole proof. On B-real the gated walk through
  every page went from 46,229 to 11,655 tokens on average (10,231 without
  the gate) and from 8 to 2.3 pages, with the same false UNKNOWNs and core
  precision and one wrong PARTIAL fewer (a withheld source whose slug spelled
  a covered facet no longer reads as missing). With `{"mode":"off"}` every
  response is byte for byte what it was.
- `memory_bench scale` (and `scale-aa`): the scale verification of the synth
  ladder 10^3–10^5 on both topologies, 2 questions per type, `timeout_s` 120 and
  `wake_resume` left out (`full` still measures it up to 10^4). It adds a far
  trace cut: `trace_far` questions, `kmp_trace` between two 10^3 entries the world
  joins only through at least 3 declared hops, followed in their declared
  direction (the directed declared diameter of the 10^3 rung, unchanged at 10^4
  and 10^5), every such pair (23 mono, 20 multi) and the same at every rung.
  `report.json` gains `scale.far_trace` (pairs, `path_found`, wall p50/p95 per rung
  and the P11 objective, p95 ≤ 30 ms at 10^5). A synth ladder may name
  `exclude_types` and `far_trace` in `modes.toml`. Existing modes ask the same
  questions as before, so their cached runs stay valid; `BENCH_VERSION` is unchanged.
- `memory_bench` synth-v1 `1.2.0`: the `negated_anchor` gold forbids only the
  entries whose only anchor is the excluded one. An entry of the subject that
  also names the excluded anchor may be cited; it is neither an answer nor
  forbidden. `excluded_refs` may therefore be empty. World digests regenerated.
- An anchor that lives in another about is still reported
  `anchor_absent_in_selection` (the bench's `anchor_in_other_about` is
  scored as a wrong reason); telling the two apart is deferred to L6, the
  lexical index, which can read an anchor's postings outside the selection.
- `memory_bench`: `BENCH_VERSION` is `kmp.memory_bench.v4`. The bench no
  longer deduplicates what it retrieves: `memory_ref::retrieved`,
  `refs.retrieved` and `retrieved_across_pages` keep every returned ref, in
  order, repeats included, so a memory returned with its evidence counts
  twice (decision of 28 Sept 2026). Citations of evidence still normalize to
  their entry. `metric_parity.json` is v3; retrieval-baseline `ndcg_at_10`
  and the all_ rows it moves are re-recorded as a reviewed change. Every v3
  run, report and world is invalidated; stores are kept.
- `memory_bench`: `BENCH_VERSION` was `kmp.memory_bench.v3`. `refs.normalize`
  (and the Rust scorecards, through the new `kmp_testkit::memory_ref`) read
  `detail:evidence:<entry>:current`, `…:relation:<n>` and suffix-less guide
  evidence as citations of `<entry>`; before, they never matched a judged
  entry. Every v2 run, report and world is invalidated; stores are kept: their
  key no longer carries `BENCH_VERSION` but `STORE_KEY_VERSION`, frozen at v1,
  so the stores built under v1 (and orphaned by v2) are read again.
- `memory_bench`: `BENCH_VERSION` is `kmp.memory_bench.v2` (the PARTIAL
  scoring rules changed meaning); every cache entry of v1 is invalidated.

### Changed

- **Breaking (continuations):** Wake/Ask cursors are `kmp2` (P14): they carry
  a digest of the item the page ended on and resume only after it, and bind
  the core and what earlier pages delivered, not what follows. A `kmp1`
  cursor is refused with the new reason `RECALL_CURSOR_ERROR_REASON_OUTDATED`
  (gRPC `ABORTED`, MCP `READ_CURSOR_OUTDATED`) and a restart call.
- **Breaking (answer semantics): top-k with lazy pages** (P14, on by default,
  not measured at scale). An ask's ranking is a head (the best 64 eligible
  candidates, diversified, repeated claims at the end of that window, then
  every rescue walked from them) and a tail (the other eligible candidates in
  rank order). A first page reads the head; a `kmp2` continuation reads 64
  tail items past its offset, so pages concatenate to the exhaustive ranking.
  Changed: repeated claims and rescues are placed after the head window, not
  after the whole list; `proof.path`, supersessions and conflicts are the
  head's; the UNKNOWN summary counts the head; a lazy page pages evidence
  only and sets `AskResponse.more_ranked` (new field 11); `page.total`,
  `sections.*.remaining` and `more_on_request` count what the reading carries.
  The lexical index reads only the candidates whose exact rank prefix can
  reach the page (plus what a rescue needs, and under the anchored gate
  every candidate naming an anchor) and certifies the answer, else reads
  more. Semantic retrieval, re-ranking, the doubt band and `max_entries`
  read the whole ranking. The head window and the continuation chunk are 64
  each and per store in `lexical-index.json` (`head_window`,
  `continuation_chunk`), read with one rule by MCP and by the gRPC server
  (from `KMP_DATA_DIR`). Lower-bound counts say so explicitly:
  `page.total_is_lower_bound` and `AskResponse.total_is_lower_bound`
  (additive fields).
- «quién» and «con» are stop words, as «who» and «with» are. Lexical index
  version `lexical-index-4`: every sidecar is rebuilt on its next ask.
- The doubt band no longer reads every candidate's terms twice: the answer
  takes back the terms the band's reading read (P10; with a warm verdict book
  the band cost +100–190 ms per ask on the real store; not re-measured).
- The memory bench follows a Trace page's `page.required_bytes`
  continuation (a relation larger than `budget.max_bytes`) instead of
  stopping on its 0-item page. Trace itself still returns whole items.
- Writes in O(delta) (P13, DESIGN L6). An ingest or `kmp_write_memory` that
  reads no neighbourhood for review asks the store point by point for what its
  translation needs instead of reading the about's neighbourhood, and the
  commit-native guard of a project store checks and publishes from the tail
  this process left (the committed file unmoved, the log ending on the same
  event) instead of exporting and comparing the whole stream; anything else
  moved sends a write to the full check. One-entry `kmp_write_memory` p50: 218 → 13 ms at 10^4 and 2,681 → 2.6 ms at 10^5; commit-native 756 → 36 ms and 8,442 → 442 ms (a process's first write still checks in full); responses unchanged.

- A `kmp_curate` path search with a goal asks Jev about its corridor
  instead of the whole selection, **on by default** (decided on 28 Sept 2026,
  accepting the lower `proposed_hops_right` floor below): at most 22 facts within four hops of
  either end over kernel pairs and declared relations (nearest to both ends
  first, then by the ends' rarer words), each fact's next step chosen among
  at most eight neighbours, and only steps that can lie on a walk to the
  goal typed. On the judged corpus, three samples with the real Jev: 3.4k–3.6k
  Jev tokens per goal search on average instead of 8.2k (the largest search
  of the corpus, 22.4k, now 3.5k–4.4k), the same paths found (0.8), no path
  through a planted bad declaration, proposed steps right 0.94–0.95 (the floor
  moves from 0.95 to 0.9411 because one search returns one path of two in
  two samples; see `docs/development/jev-evaluation.md`). The kernel proposes
  pairs for a path search only among the corridor's candidates, and none
  when no judge is configured, since such a search walks declared relations
  alone: at synth 10^4 a goal search without Jev went from 18.7 s and 3.6 GB
  to 0.73 s and 0.35 GB with the same answer. A goal-less search is
  unchanged. `curate.json` `"paths_corridor": "off"` restores the previous
  filter.
- **Breaking: a single-destination `kmp_trace` is bounded.** `to` as one
  ref with no `search` or time options used to walk everything the source
  reaches (O(reachable): 390 ms at 16k entries and 2.8 s at 10^5 on the
  scale probe's chain). It is now a bidirectional breadth-first search from
  both ends over every stored relation, under its own allowance (1024 refs,
  8192 adjacency rows, 512 hops, 16384 states; four times the bounded
  search's default, decided on 28 Sept 2026): 9–10 ms for the same far
  destination at 16k and 10^5, with a peak RSS of 52–56 MiB instead of
  73–245 MiB. Where the search meets, the answer is byte for byte the one
  the unbounded walk gave (all 365 pairs whose unbounded walk stayed within
  that allowance, on synth 10^3/10^4/10^5, the chain stores and the frozen
  real store, apart from the random continuation handle; a 74-hop
  destination on the chain, partial under the first 256-ref allowance, is
  now found). When an allowance runs out first,
  the answer is partial instead of a path: `trace` is empty, `search` says
  `direction: "bidirectional"`, the stop (`node_budget`, `edge_budget`,
  `depth_budget` or `state_budget`) and the destination in
  `unreached_targets`, a warning says it is not proof of absence, and
  `search.widen` is the same trace — every stored relation, from both
  ends, without filtering by why or evidence — with the largest allowance
  (4096/32768/1024/32768): `to` one ref and `search` with only
  `direction: "bidirectional"` and the four limits, which `kmp_trace` and
  the gRPC `Trace` now accept. A widened trace that stops again offers no
  further widen (on the chain it stops past about 2000 hops, in 28–51 ms).
  A search that exhausts a side still answers "no directed trace
  reaches" as before. The gRPC `KernelMemoryService.Trace` does the same;
  `KernelQueryService.GetContextPath` keeps the unbounded read.
- Relations proposed after a write, and every focused `kmp_curate` review,
  read a shortlist instead of the whole about: the facts that share a hard
  anchor with the new one and its 40 best BM25 matches. A write on a
  318-fact about costs 4.8k Jev tokens instead of 26.4k, with the same
  partners found (11/11) and no distractor proposed, in three samples; an
  about of at most 40 other facts is read as before.
- A `kmp_curate` review without `focus` asks Jev for orphans' partners in
  abouts of up to 120 current facts (was 60), and past that says so instead
  of going quiet. At 120, on a 118-fact about, the partner round found three
  true relations the kernel misses but also proposed eight pairs of routine
  notes (6 of 14 proposals right, against 3 of 3), for 3.7 times the Jev
  tokens. A store raises the cap to at most 512 in a new `curate.json`
  beside it (`{"partner_facts": 512}`); an about of more than 255 facts is
  then read in two stages, windows of at most 240 options and a final choice
  between their winners, every answer through the verdict book. Measured at
  512 on 238- and 316-fact abouts (3 samples each): the same gold pairs
  (3/3), 2 of 5 relations of the gold paths the kernel never pairs, and 3–6
  more pairs of template notes (precision 0.33–0.42 against 0.43–0.50), for
  3.3–3.6 times the Jev tokens (about 130k and 160k a review, $0.005–0.007)
  and 2.1–3.2 s. `curate.json` `partner_filter` (`rare_term` or `confirm`,
  off by default) measures two filters of the round's pairs; neither met its
  registered bar, so neither is on.
- Jev requests carry at most 24,000 tokens each, the state included,
  estimated at the worst density measured on the recorded cassettes (1.5
  bytes a token; a 104 KB request under the former 60k budget was refused
  with `max_tokens_exceeded`). When a state and one question cannot share a
  request, the state's texts are cut to the longest length that fits, the
  same way every time; a question that fits no request is refused before
  anything is sent. A request the provider refuses as too large is reported
  as "Jev refused the request as too large (…max_tokens_exceeded)", no
  longer as "Jev unavailable".
- **Breaking: the anchored ask gate is the default.** Every store reads
  `kmp_ask` with it (`AskGate::STORE_DEFAULT`), in `kmp-mcp` and in the gRPC
  `KernelMemoryService.Ask`, so an ask is no longer byte for byte what
  v0.23.0 answered: under `evidence_or_unknown` and `show_conflicts` a
  question that names an identifier is answered only from memories that name
  it, and every response carries `answer_status` (and `unknown_reason` when
  it is UNKNOWN). A store opts out with `{"mode":"off"}` in `ask-gate.json`
  beside it and then answers with the ⌈2/3⌉ rule of v0.23.0, without those
  fields; an `ask-gate.json` that cannot apply is reported and the default
  stands. On the judged retrieval collection the gate takes the guarded
  false answers from 0.2308 to 0 and the false UNKNOWNs of every judged case
  from 0.1429 to 0.0477, the 35 original cases unchanged
  (`docs/development/retrieval-baseline.tsv`); `RETRIEVAL_ASK_GATE=off`
  and the bench variant `ask-gate-off.toml` measure without it.
- An ask the gate answered keeps its proof past the cited core on request
  (P8). Below `budget.detail: "full"` its first page carries the cited core
  and what fits, `projection.more_on_request` counts the rest (proto
  `RecallProjection.more_on_request`, field 12) and no continuation is
  offered; `full` pages it as before. A shortened answered page restarts at
  the allowance of its whole core, not that plus 10 KB of expansion.
  `partial` and `unknown` keep paging. Every gated UNKNOWN states its
  `unknown_reason`, also when the gate answered but `max_entries` left none
  of its citations. Measured against the P1–P6 set, same answers on every
  question: tokens per `kmp_ask` journey on B-real (31 questions, 3 samples)
  11,656 → 4,778 (gate off: 10,231), hard negatives and identifier guards
  11,061 → 3,978 (v0.23.0: 6,929), synth-v1 10^3 22,935 → 13,257 (gate off:
  13,246).
- An ask's stable core keeps only the `proof.superseded` entries that touch
  a cited memory (the replaced one or its replacement). The rest follow the
  ranked evidence as expansion in section `proof.superseded`: they page like
  any other item, and an answered first page counts them in
  `projection.more_on_request`. `budget.detail: "full"` still returns every
  entry; a wake keeps all of its markers in the core. The list covered the
  whole proof path, so it grew with the store's declared history: on
  FactConsolidation-6k with its supersessions declared, the first page's
  `proof.superseded` goes from p90 5,158 / max 6,478 bytes (56 entries) to
  864 / 1,250 bytes (7 entries), and at a 3 KB ceiling the largest page from
  8,630 to 3,447 bytes. SH answers are unchanged; MH R@10 goes from 0.543
  to 0.553 because more evidence fits on the first page.
- A continuation or restart of a `kmp_ask` or `kmp_wake` page is cut from
  the first page's frozen read. A request without `budget.detail` was echoed
  on its continuation as `balanced`, a different kernel query, so none of
  them matched the frozen read; the echo now leaves it unnamed. A first page
  whose core was shortened is kept for its one restart. Ask continuation
  p95: 46 → 7 ms on B-real, 225 → 4 ms on the real store's negatives and
  guards, 324 → 3 ms on synth 10^3.
- A PARTIAL's `proof.missing` holds only what the question asked and no
  cited memory states, in the reader's words: the sources `max_entries`
  withheld are no longer listed beside them (`projection.selection_omitted`
  still counts them). An answered reading's `proof.missing` (the withheld
  sources) is no longer kept in the core of every page under the gate; it
  waits for a `full` page, as it does without the gate.
- A search term is now also a whole compound identifier (P3): `C6.24` reads
  as `c6.24` beside its parts `c6` and `24`, `c6-24` as a slug writes it is
  the same term, `C6.8+C6.9` and `C6.4/C6.5` name each identifier, a range
  `C6.1-C6.4` keeps its two ends, and `#188` and `v0.7.0` keep their numbers.
  The parts stay, so a writer who typed `c6` still reaches every `C6.x`. A
  part of a question's identifier counts toward the ⌈2/3⌉ rule only in an
  entry that names that identifier, whole or with every part and no twin
  beside it: `C6.24 local execution adapter` no longer answers with the
  `C6.4` adapter at high confidence (guarded high-confidence false answers
  on the judged collection, 0.2308 to 0.0770 before the gate). Document
  frequencies, and so IDF and co-occurrence, move across the whole store.
- `kmp_ask`, `kmp_wake`, `kmp_relate` and `kmp_curate` do the same work
  once (P1+P2): the prompt is rendered only when a read returns it, the
  candidates are ranked once per ask, proof normalization is linear, and a
  continuation page (`read_…`, cursor `kmp1:…`) is cut from the read the
  first page froze in the process instead of reading the store again. Every
  response is byte for byte what it was. Measured on the integrated binary
  (P1–P6) against v0.23.0 on synth-v1 mono: a `kmp_wake` continuation page
  from 416 ms to 17 ms at 10^3, `kmp_relate` from 661 ms to 69 ms (6.9 s to
  0.87 s at 10^4) and a one-entry write from 526 ms to 22 ms (5.8 s to
  0.23 s at 10^4). The prompt-quality journal no
  longer records the MCP reads that return no prompt (`ask`, `wake`,
  `relate`, `curate`); `kmp_trace` and the `kmp-embedded` recall still do.
- `kmp_ask` computes co-occurrence (PMI) only for the question's own terms
  (P6), from the documents that hold them, instead of every pair of the
  about, and skips a term no partner could lift over the bar
  (ln(N/df) below it). The neighbours are the same bits as the whole-store
  build, which stays as the test oracle. On the frozen real store (918
  entries) the first page of an ask goes from 368 ms to 194 ms at the median
  with the gate (160 ms without it; v0.23.0 took 660 ms); on synth-v1 10^3
  mono the ask p95 goes from 953 ms to 328 ms.

## [0.23.0] - 2026-09-25

### Added

- `kmp_curate` `mode: labels` proposes, for the facts in `focus`, a value
  under each key their about uses and they lack. The value is chosen by
  Jev among the about's values, shown by example, including values only
  history carries. Nothing is written; `kmp_relabel` applies the ones the
  agent confirms. Judged corpus, 3 samples: 6/6 right; the one fact that
  fits no value was still given one.
- `kmp_summaries_audit` checks meaning on a store opted into TypeSafe Jev.
  Jev reads each standing English summary on the page against its memory,
  and one it does not read as faithful gains the `unfaithful` weakness. The
  audit alone judges form and passes a fluent summary with the wrong
  quantity, period or polarity. Judged corpus, 3 samples: 3/3 unfaithful
  summaries flagged against 0/3 without Jev, 4/4 faithful ones left alone,
  about 130 Jev tokens per summary.
- ChronoLoom draws whole paths. `kmp_view_apply_intent` takes
  `paths: {from, to?, max_hops?}` (or `null` to clear): the view runs
  `kmp_curate` `mode: paths` over its about and projected abouts and keeps the
  answer in the shared state. Declared steps are drawn as relations, steps
  TypeSafe Jev proposes as dashed arcs labelled with their type and
  confidence, and avoided declarations as dotted ones; a panel lists every
  chain. **Declare…** on a proposed step opens a form for the person's own
  why and evidence and composes the exact `kmp_curate` apply call
  (`review_token` + `item_id`) to hand to the agent. The viewer stays
  read-only for memory: it composes the call and never runs it.

### Changed

- A focused `kmp_wake` also narrows its proof paths to the relations that
  touch a memory its kept evidence stands for. On a real store, reading 20
  focused wakes to completion took 2.0 MB against 6.1 MB unfocused (−67%;
  evidence alone gave −36%), with every required memory still delivered on
  the judged corpus.
- `kmp_curate` `mode: paths` with a `to` asks Jev only about facts within
  two steps of either end over kernel pairs and declared relations, falling
  back to the whole selection when the graph links nothing near. On the
  judged corpus: every path still found, 43% fewer Jev tokens for goal
  searches, and proposed steps right from 83% to 94%. Goal-less searches
  are unchanged: the filter lost a chain there.

### Fixed

- `kmp_ask` no longer matches a question against the address of a ref,
  only against its slug: `detail:evidence:`, the about, `entry:<kind>:`,
  the content hash and `:current` are shared by whole families of entries.
  They gave every `success_path` evidence row "evidence" and "current" for
  free, which on a real store put five unrelated entries in the cited core
  of a question about one issue. Retrieval, Jev and relate baselines hold.

## [0.22.0] - 2026-09-25

### Added

- The TypeSafe key can live in an owner-only `~/.config/typesafe.env`
  (`TYPESAFE_API_KEY=…`, or under `$XDG_CONFIG_HOME`), read when the
  environment does not set it. A host launched from a desktop session never
  reads a shell profile, so this is how it finds the key without the key
  being copied into each host's configuration. A file others can read is
  refused.
- Relations proposed after a write. With `write-relations.json` beside
  `typesafe.json`, a committed `kmp_write_memory` of memories returns
  `proposed_relations`: facts of the same about that Jev reads as directly
  related to each new memory, at most three each, typed, as a frozen
  `kmp_curate` review. Nothing is written: the agent declares the ones it
  confirms through `kmp_curate` apply. `kmp_curate` `mode: review` accepts
  `focus` to review the relations of any facts. Judged corpus: expected
  partner proposed 11/11 against 7/11 from the kernel alone, 0/4 distractors
  against 3/4, about 1.2 KB added to a write and $0.001 of Jev.

### Fixed

- A focused `kmp_wake` pages its evidence in the order Jev judged it, most
  relevant first. The projection used to re-sort Wake evidence by its JSON
  content, which dropped that order. On a real store, the evidence for an
  intent about one issue now opens with that issue's decisions.
- `kmp-mcp update` refused any newer release that added a tool: the
  engine proof held the new engine to the surface the running build knew,
  so 0.20.1 could not update to 0.21.0 (`unexpected=["kmp_curate"]`). A
  release newer than the running build is now held to its version and to
  answering only KMP tools; older and same releases stay exact. From 0.20.1,
  update with the 0.21.0 binary itself (`kmp-mcp-v0.21.0-<target> update`).

## [0.21.0] - 2026-09-25

TypeSafe Jev joins KMP as a cheap second reader. It is opt-in per store and
measured case by case. Only what improved quality or cut what the agent reads
was kept.

### Added

- `kmp_curate` reviews and applies the relations of one or several abouts.
  - `mode: review` reads the selection the way `kmp_relate` does and writes
    nothing. It returns `missing` pairs of current facts that nothing
    declares, and `suspect` declared relations whose why and evidence Jev
    doubts.
  - Missing pairs come from checkable kernel signals, now inside one about
    as well as across abouts, and from partners Jev picks for facts nothing
    else paired. Each pair carries the relation type Jev would choose.
  - `mode: apply` declares accepted items through the writer's own review.
    First Jev checks the item's support and type. It also asks which way the
    relation runs, as a choice between two dated sentences without the
    author's why, and holds back an item written the wrong way round.
  - Every doubt and suspect says why it was raised (`reasons`: support, type,
    direction).
  - Jev only chooses among offered options, so the agent still writes every
    relation.
  - On the judged corpus it finds 11/11 missing relations against 7/11
    without Jev. The agent reads 12.6 KB instead of the 133 KB of doing the
    same by hand through `kmp_relate`.
- `kmp_curate` `mode: paths` finds whole chains from `from` (to `to`, or as
  far as they go) across one or several abouts.
  - It joins declared relations with the consequence and cause steps Jev
    proposes among the facts it judges on the way.
  - Without `to`, it follows consequences of consequences.
  - The declared relations a result walks are audited, and those whose why
    does not hold are left out and listed under `avoided`.
  - Proposed steps are frozen under `review_token`, so `mode: apply` can
    declare them.
  - Judged corpus: paths found 4/5 against 0/5 over declared relations
    alone, with 81–87% of proposed steps right. No returned path walks a
    planted bad declaration. An answer is about 2 KB, against 133 KB to trace
    it by hand.
- Optional Ask re-ranking, enabled by `rerank.json` on top of
  `typesafe.json`.
  - Jev judges whether each admitted passage answers the question. Its order
    joins the RRF fusion as a channel.
  - The cited core, `because` and confidence stay lexical. Entries reached
    only this way carry `reached_by: rerank`.
  - `pool_size` goes up to 400 with `excerpt_chars` from 200 to 2000. On a
    large store, only that wide pool reached answers the lexical ranker never
    listed.
  - Judged corpus: Ask MRR 0.19 → 0.94.
- Focused `kmp_wake`, enabled by `wake-focus.json` on top of `typesafe.json`.
  - With a stated `intent`, Jev judges which admitted evidence matters for
    resuming that work. The packet keeps it and withholds the rest.
  - Judged corpus: required memories 15/15 against 14/15, and 27% fewer bytes
    on the first page (up to 45% on a 318-fact store).
- The Jev opt-in: `typesafe.json` beside the store and `TYPESAFE_API_KEY` in
  the environment. The text of the facts judged is sent to TypeSafe. Without
  the opt-in, or when Jev fails, every tool keeps its ordinary behaviour and
  says so in a warning. Judgements are frozen for continuation pages.
- A judged evaluation of Jev with KMP.
  - The corpus is `crates/kmp-testkit/judged/jev_cases.json`: a bilingual
    payments journal and a 318-fact store with lexical traps.
  - `jev_kmp_scorecard` scores it against floors in
    `docs/development/jev-baseline.tsv`.
  - `scripts/ci/jev-baseline.sh` replays it from a recorded cassette, with no
    key and no network.
  - `KMP_TYPESAFE_CASSETTE` and `KMP_TYPESAFE_CASSETTE_MODE=record|replay`
    record and replay a store's judgements.
  - `scripts/eval/jev-samples.sh` records several samples, because Jev is
    not deterministic.
  - The retrieval scorecard gains the `RETRIEVAL_RERANK` and
    `RETRIEVAL_MAX_ENTRIES` arms.
  - `docs/development/jev-evaluation.md` holds the decision table for each use
    case. It records what was kept and what was removed: direction is not
    asked in the audit, and the author's why is not sent to Jev when asking
    direction.

### Fixed

- Store leases are process-owned POSIX record locks. Before, a lease held
  as an `flock` was inherited by any child spawned while it was held. That
  could make the removal guard report a store as active in another KMP host,
  and made a lifecycle test flaky.

## [0.20.1] - 2026-09-24

### Changed

- The relation vocabulary (quality, allowed classes and when to use each
  relation) moved from three copies in `tools/list` to `kmp_guide` topic
  `write`, which returns it as `card.relation_vocabulary`, projected from the
  same writer spec. The `rel` schemas keep the enum, the doctrine and a pointer
  to the guide. `context_id` and `purpose` are described once in the session
  instructions instead of on every verb. A session starts with 22,635 reference
  tokens instead of 25,214 (o200k_base, −10%); the eleven native journeys still
  pass the evidence oracle (#850).

### Fixed

- `update`, `setup` and `doctor` no longer fail with a false plugin tree
  mismatch when Hermes is installed. Only Claude Code and Codex, which install
  the marketplace plugin tree, take part in tree parity; the Hermes home is no
  longer digested as one. A real mismatch names the hosts whose trees differ
  and their digests (#849).
- `kmp-release guide assets apply` now requires `--data-dir` and ingests only
  there. It used to fall through to the user's selected memory store and replace
  the installed guide with a development one (#850).

## [0.20.0] - 2026-09-24

### Changed

- The default `tools/list` catalogue no longer advertises `outputSchema`, and
  the four time verbs are one `kmp_time` tool with a required `move`
  (`rewind`, `forward`, `goto`, `near`). Fifteen tools instead of eighteen;
  a session starts with 25,214 reference tokens instead of 52,075 (o200k_base).
  `KMP_MCP_OUTPUT_SCHEMAS=1` restores the output schemas byte for byte.
- Wake cites evidence by identity: `causal_spine[].evidence_refs` resolve to
  `proof.evidence` ids from the graph, and relation prose that no stored source
  holds stays inline in `evidence`. `current_state` lists live memories as
  `<ref> (<kind>): <summary>` before explanatory relations; containment and
  support edges stay in the proof and out of the state and the spine.
- Proof paths join a hop to a source only through the graph (an endpoint, or a
  source supporting an endpoint that holds the hop's own text). Equal text in an
  unrelated source is no longer cited.
- Continuation pages carry only new items: the core is sent once, and
  `page.repeat_core=true` sends it again to a host that lost page 1.
  Continuation actions are short handles (`{"continuation":"read_…"}`) whose
  calls the server retains for 24 hours; the original arguments plus
  `page.cursor` still work. Progress is one lean `projection` block
  (`kmp.recall.projection.v3`).
- Measured on eleven native journeys against 0.19.0: every journey passes the
  evidence oracle (0.19.0 passed three), 17 calls instead of 37, and 52% fewer
  reference tokens per journey. See
  `docs/development/agent-token-optimization-report.md`.

### Removed

- `kmp_rewind`, `kmp_forward`, `kmp_goto` and `kmp_near`: call `kmp_time`
  with the matching `move`. Continuation handles saved under the old names no
  longer resolve.
- `WakeClaim.evidence_ref` (proto field 3 reserved), `truncation`
  (`RecallTruncation`, `RecallOmitted`), and the section counters `eligible`,
  `total` and Inspect `page.omitted`. Cursors from earlier projection contracts
  are rejected.
- The L0 summary's `Next:` line no longer names a historical relation as the
  next action; it reads `none recorded`, and Wake `next_actions` stays empty
  unless memory records an action.

### Added

- `scripts/performance/token_harness`: a pinned tiktoken meter over retained
  MCP captures, synthetic Wake/Ask/write scenarios, a deterministic evidence
  oracle and a paired baseline/candidate comparison.

## [0.19.0] - 2026-09-22

### Added

- Hermes Agent converges as a third native host in the kmp-mcp lifecycle,
  alongside Claude Code and Codex. Registration runs through Hermes' own CLI
  (`hermes mcp add kmp --command kmp-mcp`), skills mirror from the plugin tree
  into `$HERMES_HOME/skills`, and runtime status is read from
  `hermes config get mcp_servers` as registration evidence — never hand-edited
  config. Hermes consumes the shared engine by PATH name and owns no versioned
  plugin cache.

## [0.18.9] - 2026-09-15

### Changed

- Native MCP tools now declare explicit read-only, open-world and destructive
  annotations. Current-state replacement modes are labeled conservatively;
  canonical memory and authored card events remain preserved. The submission
  worksheet includes per-tool justifications and synthetic review scenarios.

## [0.18.8] - 2026-09-15

### Fixed

- Authored Condense card revisions now enter append-only event history in the
  same transaction as their projections. Rebuild and portable export/import
  preserve those revisions without changing canonical memory bodies or proof.
- Historical compact reads select the card version available at the requested
  time. Successful Condense writes also update the maintained project bundle.

### Changed

- SQLite stores upgrade automatically from format 3 to format 4. Existing cards
  become explicit baseline events; previously overwritten revisions cannot be
  recovered. Stop older KMP processes before upgrading a shared store.
- Portable bundles containing card events use event format 3; memory-only
  exports retain format 2. Older engines reject the upgraded store and card
  bundles. After adopting legacy cards, export the project bundle before the
  next guarded write if its maintained bundle is behind the store.

## [0.18.7] - 2026-09-15

### Fixed

- Installation guides now include explicit first-store guide synchronization
  after setup and restart, including recovery from `GUIDE_UNAVAILABLE`.
- Public documentation and installed guides now match current summary writer
  fields, temporal intervals, store and portable bundle formats, release
  checksum names and version-matched engine resolution.
- Save, data sharing and remote backend guidance now distinguish local export
  from Git publication and document backend availability limits. Contribution
  instructions reference the existing checks.

## [0.18.6] - 2026-09-15

### Added

- Source-bound consolidation views retain versioned derived text alongside
  canonical memories, with explicit source revisions, invalidation and
  compare-and-swap updates. Views survive full SQLite backups; canonical
  event-only export and import do not include them.

### Fixed

- Conditional MCP arguments now retain their named shapes in host-facing
  schemas instead of collapsing into opaque objects. Native schema checks
  cover the change; the desktop host still needs a reload to expose it.
- Pending semantic writes now offer review-context expansion only for abouts
  already present in memory, avoiding Wake actions for uncommitted new abouts.

### Changed

- Acceptance reports now retain source, clock, catalogue and physical-query
  evidence for views, semantic writing and proof traversal, including measured
  regressions and remaining host and end-to-end evaluation limits.
- The marketplace audit identifies the matching legacy local KMP card and
  documents its owner and the remaining fresh-install and update checks.

## [0.18.5] - 2026-09-14

### Added

- Compact Trace proof reads now recommend up to eight bodies to condense,
  ranked by selected route or complete seek-group sharing, body size and ref.
  Each candidate carries the exact source identity and card expectation to use
  after reading the canonical body. Valid cards, cards after the historical
  cutoff and bodies below 1024 bytes are excluded with separate counts.

### Changed

- Condense guides and examples now teach candidate selection and direct reuse
  of source and card expectations. Recommendations remain orientation, never
  proof; the size floor does not guarantee that writing a card saves context.
- Repository contribution instructions now base new work on `main`, reflecting
  the delivery of the former integration tracks.

## [0.18.4] - 2026-09-14

### Changed

- Performance work across SQLite lifecycle, store leases, lexical indexing,
  recall sizing, graph adjacency, dimensional reads and ChronoLoom startup now
  reuses bounded state and avoids repeated scans while preserving snapshot and
  revision boundaries.
- ChronoLoom scene and projection paths, quality metrics and compressed assets
  now retain or stream exact data more efficiently, with reproducible evidence
  and benchmark controls for the optimized paths.

### Fixed

- SQLite checkpoint contention, temporal selection, isolated graph catalogue
  reads and release-time performance evidence now have regression coverage and
  preserve the existing native parity contracts.

## [0.18.3] - 2026-09-13

### Changed

- Embedded dimensional reads now batch anchor lookups under one consistent
  SQLite snapshot, reducing repeated scans while preserving read parity and
  clock-aware filtering across memory dimensions.

### Fixed

- Large dimensional reads no longer repeat linked-JSON work for each about;
  the optimized path keeps embedded behavior aligned with the native parity
  contract and its snapshot boundaries.

## [0.18.2] - 2026-09-13

### Added

- ChronoLoom now exposes batched memory-node reads and retains certified visual
  projections across compatible interactions, reducing repeated graph and scene
  work while preserving snapshot and revision boundaries.

### Changed

- ChronoLoom framing, scene retention and projection caching now share explicit
  revision-aware contracts, with benchmark controls and performance notes for
  the viewer path.

### Fixed

- Viewer interactions no longer rebuild compatible visual projections or
  discard retained scenes unnecessarily, while embedded and gRPC memory-node
  reads remain parity-tested.

## [0.18.1] - 2026-09-13

### Added

- `kmp_summaries_audit` returns, in one call, where every memory of an about or a named set stands with respect to its English search summary: missing, refused by the lint with its own faults, standing, or needing none. A summary that stands and still retrieves little carries deterministic weakness signals — thin, repeated across the about, undiscriminating, stale after a later rewrite — which are warnings and never refusals. The reading generates no text, changes nothing and pages under the usual byte ceiling. This adds a fourteenth memory tool to every host's catalogue, which is a real context cost and pulls against the tool-surface reduction tracked in #544; the read half of the summary backfill was otherwise reachable only from a terminal.

### Changed

- The doctor's summary count, `kmp-mcp summaries pending` and `kmp_summaries_audit` are three projections of one reading, so they cannot disagree. `summaries pending` now accepts several abouts instead of refusing the second.

### Fixed

- An update no longer removes the plugin-cache versions it supersedes. A
  session that was already open dispatches its skills out of the version
  directory it started in, so deleting that directory left it invoking skills
  at paths that no longer existed until its host restarted. The update names
  what it superseded under `plugin_caches` as `deferred`, and the next engine
  start removes it. The cache holds an extra version or two in between.

## [0.18.0] - 2026-09-12

### Added

- Trace fetches selected path entries and typed evidence sources together, preserving their provenance, attachment clocks and explicit missing or incomplete proof. Both destination search and evidence discovery use the same materialization contract.
- Body descriptors expose stored record sizes and exact revisions before canonical text is fetched. `max_body_record_bytes` admits a deterministic prefix; named expansion actions bind requested refs to the selection manifest and reject a changed selection before returning text.
- `kmp_condense` stores a reader-authored card for one entry or evidence source, bound to its body revision and record digest. Fresh compact Trace reads reuse valid cards; stale, absent, wrong-language or post-cut cards do not silently fall back to canonical bodies.
- The progressive guide includes a Condense topic, a short worked card and a complete descriptor→expansion→card→compact example. Audit starts with a brief map and keeps detailed routing and proof guidance available on demand.

### Changed

- Inspect reduces repeated response-sizing work while preserving canonical objects, selected evidence, byte ceilings and exact continuation behavior.
- ChronoLoom refreshes its light and dark themes, navigation and controls. Empty temporal lanes remain explicit; memories without an occurrence time remain discoverable on their observation or ingestion clock.
- Embedded MCP operations have separate handlers; request mapping is shared at the embedded/gRPC boundary. Surface maintenance documentation identifies the source, generated guide assets, behavioral checks and host activation evidence for future changes.

### Fixed

- A named canonical expansion that is deferred by its body budget no longer leaks compact card text.
- Current and historical tool inventories account for Condense without requiring it from older released engines.
- Condense uses the persistent agent name when its author is omitted. Body-option rejections link to the reader example, and schemas accurately describe descriptor provenance, compact precedence and UTF-8 byte limits.

Body admission counts stored Details records, not response tokens or peak RAM.
Cards are derived orientation, never proof; relationships retain their original
`why` and `evidence`. Finishing pages or expansion actions does not establish
semantic completeness. Focused native controls and small reader-use checks
support this release; they do not establish universal convergence or savings
for every memory size.

## [0.17.0] - 2026-09-11

### Added

- Bounded Trace discovery for known destinations or evidence roles from a seed, with directed relation moves, alternative routes, dimensional preferences and explicit work limits. Contextual discovery finds intermediate sequences and preserves minimum-hop ties; joint groups can require the same event, anchor or witness without treating a path as semantic proof.
- Compact neighborhood review before rich semantic links are committed, including links within a batch. Exact continuations preserve the proposal, and changed context requires another review. SQLite checks reviewed revisions and commits events, receipts and projections atomically across sessions.

### Changed

- Semantic writers may omit observation time. KMP assigns the exact ingestion instant; record overrides remain explicit, null clears the packet default, and unknown occurrence stays unknown. A member's generated relations and evidence support keep its effective observation.
- Relations and evidence support associations retain their own declaration clocks, separately from endpoint event times and original source dates. Temporal proof excludes declarations learned after the selected observation cutoff.
- Partial reads begin with `READ_INCOMPLETE`, including for unregistered agents. Completing the selected entries does not imply that every proof page has arrived.
- Trace reports incompatible destination/seek options together. Guide cards and executable examples teach relation direction, event/check separation, clock defaults and contextual evidence discovery.

### Fixed

- Preserve member observation times when merging semantic batches, including null overrides, replay and restored historical clocks.
- Keep embedded graph, source and body reads on one store snapshot; batch typed Inspect source reads and avoid rendering discarded temporal prompts.
- Preserve RFC3339 precision and offsets and admit dimensional labels only on the selected clock. Late evidence associations no longer enter earlier proof merely because their sources are old.
- Preserve possessive identifiers in faithful English renderings and repair the four-clock example's detail and expansion scope.
- Restrict the development loop to draft pull requests or manual runs. Binary size remains visible without an arbitrary fixed failure ceiling.

Native controls and small agent-use trials support this cut. Full route-body
materialization, broader agent convergence and independent benchmark results
remain pending; this release does not claim complete evidence for every question.

## [0.16.0] - 2026-09-10

### Added

- Persistent agent identities and consultation contexts, with a concise initial scheme, focused verb cards, extended examples on demand and deterministic next-move recommendations. The optional protocol-adviser skill prepares the guide for a dedicated helper agent.
- Short continuation handles execute bound read actions across restarts without reconstructing arguments. Temporal reads can select exact entry refs and include bounded related evidence, with explicit unavailable and limited dependency counts.
- Opt-in shared passages and citation uses reduce repeated response text while preserving evidence and provenance. The context composer supports complete dependency groups and validated overlapping source spans.

### Changed

- Semantic writes accept exact local IDs with or without `@` and infer a relation class only when its vocabulary determines one unambiguously. Validation keeps ambiguous classes and missing local targets actionable.
- Write acknowledgements distinguish committed commands, idempotent replays and previews; report accepted clock coverage; and expose canonical relation direction with local IDs.
- Recall reports unread evidence and relations by section. Full-detail temporal actions preserve the original verb, cutoff, scope and proof selection.
- ChronoLoom embeds its unchanged renderer compressed and caches the decoded source, reducing binary size while preserving the HTTP and MCP App resource.

### Fixed

- Preserve partial calendar dates without inventing missing years, and recognize equivalent complete calendar renderings.
- Enforce HTTP grants on semantic packet labels, nested refs, relation targets and search-summary records.
- Replay Markdown guide examples against the progressive MCP contract and preserve previously applied temporal-detail selection fixes.

Native agent use checks and complete-evidence regressions support this increment. They do not establish a broad benchmark result. Guidance for separating execution from a later verification and the benefit of batched proof reads remain under investigation.

## [0.15.0] - 2026-09-09

### Changed

- **Breaking:** semantic writes use one `memories` packet with local IDs, per-record evidence and label arrays. `search_summaries` is a separate batch operation. The former `current`, `intent` and process `scope` writer shape is rejected.
- **Breaking:** dimensional identity includes the owning about, label key and value. Multiple values under one key and identical values under different keys remain distinct memberships. Previous dimensional/store formats are unsupported; this release does not provide a legacy adapter or migration.
- Writer previews validate against the selected store. Commits are atomic and return compact acknowledgements with immutable, inspectable receipts. Field-level feedback reports independent repairable errors together while preserving backend error categories.
- Temporal verbs accept direct intervals and selective entry fields. Temporal, Inspect, Trace, Relate, Ask and Wake reads supply executable continuations, budget recovery and restart actions with their bound arguments. Changed selections invalidate cursors.
- Wake separates temporally selected proof from unbounded about context and declares dimensional scope. Guide examples cover the revised writer, source memberships, four clocks, aliases, receipts and complete navigation.

### Fixed

- Preserve coordinates when canonical ingest repeats an existing `contains_entry` membership.
- Preserve evidence through bounded typed recall and bind relation continuations to the complete selected content.
- Bound historical Goto proof at its cursor or a stricter interval end, so later relations and replacements do not rewrite earlier knowledge.

The initial agent schema that expands with use and persistent consultation profiles are planned for a subsequent increment. Qualitative agent writing checks do not constitute a completed independent writer/reader benchmark.

## [0.14.0] - 2026-09-08

### Added

- Progressive agent guidance: a brief Markdown entry links to extended verb
  guidance, five basic lessons and nine advanced memory journeys. Examples
  teach typed writing, evidence-backed relations, labels, four clocks,
  cross-about identity, quantities, uncertainty and shared ChronoLoom review.
- Inspect continuations can set `page.repeat_object=false` after retaining
  the first object. Later pages return its ref and `object_reused=true` with
  the remaining evidence and links; the cursor still rejects a changed object
  or selection. Default responses remain unchanged.
- Experimental, opt-in loopback semantic retrieval for the embedded backend,
  with bounded dense/BM25 candidate fusion, pinned model revisions, source
  fingerprints and ordinary-retrieval fallback. Similarity supplies proof
  candidates and does not establish an answer or remove UNKNOWN.
- Optional source-linked formation and cited-mention identity helpers outside
  the deterministic kernel. They preserve originals and record generated
  claims and their verification; their quality still requires independent
  evaluation and they do not run automatically on ordinary writes.

### Changed

- Shorter agent bootstrap and read-schema descriptions, with extended usage
  consulted by verb. Guide maintenance is documented for agents and humans;
  editorial wording/layout gates and dedicated guide-maintenance layers are
  removed.
- ChronoLoom identifies its inspector as the current record, distinguishing
  current status and links from the scene's historical time window.

### Fixed

- Recall preserves cited evidence when previews are shortened, keeps ranking
  across pages, reports selection omissions and explains stalled expansion.
- Historical queries retain the proof available before a later resolution;
  temporal selectors use the entry's labels before narrowing returned lanes.
- ChronoLoom validates projected layers, preserves declared equivalences
  between planes and follows relation targets outside the current window,
  including memories written after the viewer opened.
- Writer parameters remain directly exposed in the MCP schema. Guide language,
  identity-boundary and budget descriptions match native behavior, and the
  human guide opens with its welcome readable.
- Release tools resolve their checkout at invocation time, including explicit
  roots, rather than using the checkout where the binary was compiled.

## [0.13.0] - 2026-09-06

### Added

- ChronoLoom shows loading feedback while changing clocks, adding or removing
  about layers, and reading evidence. Content fades between updates, with
  accessible status announcements and reduced-motion support.
- ChronoLoom's shared-control panel names the human or agent behind the last
  move and its explanation. Revision-checked human takeover preserves the
  frame and undo history, over both loopback HTTP and the negotiated MCP App.
- One 3D scene with about planes, a flat camera, ordinary label filters and a
  shared UTC brush with exact dates. `projection.abouts` explicitly compares
  up to five additional contexts through the existing bounded projection API.
  The bundled Three.js renderer replaces PixiJS; no runtime network dependency.

- The visual projection carries the label, not only its key. `VisualBin` and
  `VisualCluster` come one per `(dimension, scope_id)` pair, so a lane can
  show the rows its values partition it into; `labels[]` lists every label
  the about holds, most used first, with how many entries stand in it across
  all time and inside the projected range — read before the read's own
  filter narrows the bundle, so a label empty in this range is listed as
  empty rather than left out. A coordinate now says how it came to stand on
  its entry: `method`, `why` and `motivation` off the `contains_entry` edge,
  empty for a label given at write and `kmp_relabel` with its why for one put
  there later. Additive proto (`VisualLabel`, `ProjectVisualResponse.labels`,
  `VisualBin.scope_id`, `VisualCluster.scope_id`,
  `TemporalCoordinate.method / why / motivation`). ChronoLoom uses this
  catalogue for ordinary label filters within about planes; the projection map is
  [docs/architecture/chronoloom-labels.md](docs/archive/architecture/chronoloom-labels.md).

- The view speaks the whole selection. `/api/projection` takes `scope_ids`
  and `labels` — the latter as `key op value|value`, joined by `;`, with the
  kernel's four operators — so the viewer asks with the same
  `DimensionSelection` every read fills, where it used to know `dims` and
  `scope` alone. The view state gains `projection.labels` in the selector
  shape every read takes under `dimensions.selectors`: `kmp_view_apply_intent`
  accepts it, resolves each key and `in` value against the about's catalogue
  the way it resolves dimensions, and reports what the about does not hold as
  unhonored rather than drawing an empty loom; the browser's report carries
  a person's chips as labels alone, so it never wipes the overlays an agent
  aligned. ChronoLoom adopts a snapshot's labels, asks the projection through
  them, and wears them as chips a person can take off.

## [0.12.2] - 2026-09-05

### Fixed

- `uninstall` can remove the one engine `doctor` sends you there for
  ([#520](https://github.com/underpass-ai/kmp/issues/520),
  [#523](https://github.com/underpass-ai/kmp/pull/523)). A superseded engine
  earned a warning naming `kmp-mcp uninstall` as its repair, and unscoped that
  command proposes the whole installation — both engines, the memory, every
  plugin tree, the Codex prompts — so the narrow fix and the total one were
  the same keystrokes. `--engine <absolute-path>` now selects one executable
  the way `--store` selects one memory, and the warning carries the path, so
  the advice is the command. The selection checks the file's name rather than
  running it to ask its version: a verb whose next step is deletion must not
  be the thing that executes an arbitrary path first.

- The dry run says when a host is still reading what it lists. Claude Code
  records the sessions reading a plugin version under `.in_use`, and a host
  that started before an update keeps serving the engine it opened — the
  registration moves, the process does not. Those markers are now read, each
  process id put to the platform so a crashed host's leftover file cannot
  refuse a removal forever, and the line reads `held`, naming the host and
  the pid to restart, where it used to offer a live engine for deletion in
  silence. `held` is kept distinct from `kept`: one is a restart away, the
  other is final. Nothing here ends a process.

- `leftover` separates what the retired standalone wiring left behind from
  the plugin trees that serve you now, which a flat list of `host files` could
  not. It also finds the shell scripts beside a standalone engine, which
  nothing had ever mentioned: the engine survey looks in that directory for a
  `kmp-mcp` and walks past everything else, so removing the Codex `/kmp-`
  prompts still left the shell half of a retired install and no line saying
  so.

- Shipped guide abouts stay out of a project's committed memory bundle
  ([#505](https://github.com/underpass-ai/kmp/issues/505),
  [#522](https://github.com/underpass-ai/kmp/pull/522)). The same guide
  abouts are filtered from both the live-store and committed-bundle preflight
  comparisons, so `doctor` stops reporting divergence a repository could not
  act on; explicit full exports are unchanged, a legacy guide-bearing bundle
  is cleaned on the next authored write, and the diagnosis of one is now a
  repairable warning rather than a failure.

## [0.12.1] - 2026-09-05

### Added

- `kmp-mcp setup` and `kmp-mcp update` install the lexical-bridge table,
  once for the machine, at `<user data home>/kmp/lexical-bridge.kmpb`
  ([#517](https://github.com/underpass-ai/kmp/issues/517),
  [#518](https://github.com/underpass-ai/kmp/pull/518)). `0.9.0` shipped
  the mechanism that lets `kmp_ask` reach a memory written in another
  language and never shipped the table it reads, so the feature was off for
  every installation, and off silently. Every release now publishes
  `kmp-lexical-bridge.kmpb` with its `.sha256` as its twenty-first and
  twenty-second assets. `setup` fetches the checksum first and downloads
  nothing when the machine already holds that table, verifies the bytes
  against the published digest and proves they parse before writing them,
  and reports what it did under `lexical_bridge` in the receipt —
  `installed`, `already_current`, `declined` or `unavailable`, with
  `crosses_languages` saying what `ask` can do now. It is never a gate: a
  release that publishes no table, a network that will not answer and a
  filesystem that refuses the write all leave a converged installation
  behind and say so. `--no-lexical-bridge` declines; `--lexical-bridge FILE`
  installs a table built with `scripts/lexical-bridge/`, and when the
  release's table later replaces one the machine held, the receipt names
  the digest it replaced as `replaced_sha256`.
- The shipped table: 177,388 Latin-script words, 13.3 MB, built from the
  teacher model's `bert-base-multilingual-uncased` tokenizer vocabulary
  joined with LaBSE's, both Apache-2.0, so the artifact carries the
  product's licence and no other. Measured on the MUSE Spanish–English
  dictionary it holds 70 % of the pairs and bridges 0.87 of those at the
  kernel's 0.45 bar with 0.001 random pairs crossing it; on the judged
  collection every recorded floor holds and one known-failing case closes.
  Its provenance, the licence policy the vocabulary is chosen under and
  every number measured on it are recorded beside it in
  `distribution/lexical-bridge/README.md`.

### Changed

- The lexical-bridge loader reads three places, nearest first: whatever
  `KMP_LEXICAL_BRIDGE` names, `<data dir>/lexical-bridge.kmpb` for one
  store alone, then the machine's table. A store that carries its own table
  means to, and a malformed one there is reported rather than reached past.
  `kmp-mcp info` and `doctor` say which table a store would read and, when
  there is none, name `kmp-mcp setup` as the way to get one.

## [0.12.0] - 2026-09-05

### Added

- `kmp_relabel`, the fifteenth tool: change the labels one memory stands
  in without rewriting its text. `add` and `remove` name labels as
  `key: value` pairs, `why` says why, and the kernel reads the memory's
  coordinates and the about's catalogue itself. Refused, naming what the
  memory stands in: a label it already stands in, one it does not, a value
  already used under another key in the about, and taking its last label
  off; a new label that resembles one the catalogue holds is refused under
  strict and written with a warning otherwise, with `options.labels_new` to
  insist. A label added late inherits the memory's clocks — its earliest
  start on each clock and its latest end — so its time does not move; its
  own instant lives on the edge it added (`method: kmp_relabel`, the why as
  rationale, "Relabelled by <actor> at <observed_at>" as motivation) and in
  the event log. The result says what was added and removed, every label
  the memory stands in now, which were created, and which resemble one the
  about holds. On the wire: `KernelMemoryService.Relabel`, `RelabelRequest`,
  `EntryLabel`, `RelabelResponse`, `RelabelledMemory`, additive; in the
  log, one `memory_relabel` change per call, projected as `contains_entry`
  edges added and removed and nothing else, through the new
  `ProjectionMutation::RemoveNodeRelation` every projection writer
  implements.
- `dimensions.selectors` on `kmp_wake`, `kmp_ask`, `kmp_relate`, the
  temporal verbs and `kmp_view_open`: predicates over the labels an entry
  stands in, `{ key, op, values }` with `in`, `notin`, `exists` and
  `notexists`, all of which must hold. `mode`, `include`, `exclude` and
  `scope_ids` read one coordinate at a time and keep an entry when one of
  its coordinates passes; a selector reads the whole entry as key -> values,
  so `{ key: task, op: notexists }` keeps only the entries with no task
  label, where `exclude: [task]` keeps every entry that also stands in a
  process. The two are not duals and are documented as such. An entry
  without the key satisfies `notin`, as in Kubernetes. A hard filter, never
  a score. With `scope: all_abouts`, `exists` and `in` narrow the abouts
  through the index the way `include` and `scope_ids` do, and the Neo4j
  index now matches a dimension kind the way the embedded one already did.
  On the wire: `DimensionSelection.selectors`, `LabelSelector`,
  `LabelSelectorOperator`, additive.
- The temporal verbs warn when a sequence cursor is compared across more
  than one label, naming the labels: a sequence is a counter per label, so
  the order across them is not one the caller defined. Pin one with
  `dimensions.scope_ids` (with `mode: only` and `include` when the value
  serves two kinds) and the warning goes; a selector keeps whole entries,
  so it does not pin a counter.
- `kmp_wake` returns `labels`: the catalogue of the abouts it read — every
  label their entries stand in, a coordinate's `dimension` kind read as the
  key and its `scope_id` as the value, with `entries` and
  `last_observed_at`, the current about first and then by use. A writer
  reads it before naming a label on a new memory, so what exists is reused
  instead of guessed. The most used labels are the first expansion the
  packet fills; the rest follow the causal spine, and `truncation` reports
  what did not fit. Nothing of the core is shortened for a label.
- `kmp_write_memory` accepts `labels`, `key: value` pairs for any facet
  that catalogues the about — `component`, `release`, `customer` — beside
  the well-known `scope.process`, `scope.task` and `scope.episode`. Each
  label becomes a coordinate with the same clocks; a key is an identifier
  a filter can name; a value already used under another key in the same
  write is refused naming both arguments. The response lists
  `labels.written` and, after a commit, `labels.created`: the labels the
  about did not hold before, so vocabulary grows in the open.
- `kmp_ingest` reports `memory.created_dimensions`, the namespaced
  dimension nodes an ingest declared for the first time.
- Does one resemble it? A new label is folded — case and separators
  forgiven, nothing else — and compared against the about's catalogue. The
  kernel never renames in silence: under `kmp_ingest`'s `label_policy:
  refuse` (what a strict `kmp_write_memory` sends) the ingest is refused
  naming both labels; under `warn` (the default, and a lax write) it is
  written and said in `warnings` and `memory.resembling_labels`, which the
  writer returns as `labels.resembling`. `options.labels_new` on the
  writer, or the dimension metadata `writer_intended_new: "true"` on a
  raw ingest, insists on a label the writer read the catalogue for. The
  threshold lives in a bench of label pairs in `kmp-domain`; it is lowered
  by adding pairs there and reading what moves.

### Changed

- `kmp_relate` shares its cap of 500 coordinate relations out among the
  labels it reads, narrowest label first: each label may take an equal
  share of what is left, and what a narrow label does not use flows to the
  wider ones after it. A label a handful of facts stand in is always read
  whole; a label every fact stands in is the one cut, since its pairs grow
  with the square of its width. The warning that counts what was left out
  now names the labels that lost it, most first, so a reader knows which
  one to narrow. The order of `coordinate` follows: narrow labels before
  wide ones, and the same store still reads the same way every time.
- `kmp_relate` relates two abouts through a label, never through a bare
  scope: a coordinate relation, a tension's shared scope and a proposal's
  `+2` now require the same `dimension` kind and the same scope on both
  sides, and each carries the kind in a new `dimension` field beside
  `scope_id`. `owner=kmp` and `repo=kmp` share a value and relate nothing.
  Within an about a scope id names one label and keeps the kind of its
  first use, which the ingest already enforced; the writer's message now
  says so.

## [0.11.0] - 2026-09-04

### Added

- One relation may cross an about, and only as a declaration with proof.
  `kmp_write_memory` accepts in `connect_to` a ref of another about only
  with `same_event_as` or `same_entity_as`, class `evidential`, `why`,
  `evidence`, and the proposal `kmp_relate` returned in the new
  `read_context.relate_proposals` — its `from`, `to` and `proposed_by` as
  they came back, one of the two refs belonging to the writing about. The
  compiled ingest stamps the edge `method: kmp_relate:<signals>`; the
  kernel admits a relation across abouts only when it carries that stamp
  with why and evidence, and only to a ref it verified exists somewhere;
  the edge lives in the writing about and the other about does not change.
  Raw `kmp_ingest` is held to the about boundary at the MCP boundary
  itself, before any backend, so nothing but the writer declares one, and
  the reference boundary that refuses every foreign ref is untouched. From
  then on `kmp_relate` shows the edge as declared while still proposing the
  pair by its key, `kmp_ask` across the abouts cites the declaring entry
  beside the other about's outcome as the same thing in other words
  (`restated_from`, `restated_via: same_event_as`), and `kmp_trace` between
  the two abouts walks it: the read gate was already reachability, and the
  path search was already graph-wide. The identity relations' writer spec
  says so; the two judged banks gain `writes` through `kmp_write_memory`
  and a case each: an ask that cites across abouts through the equivalence,
  and a relate that shows a materialized proposal as declared. The ask case
  judges two refs, so `recall_at_1` records 0.8429 for 35 cases against
  0.8529 for 34, by construction and not by ranking, while `recall_at_5`
  rises. On the way, a rescued equivalence now cites the memory's own text
  before its evidence: left to the stable key, three evidence items filled
  the cap while the entry they support stayed out. The refusals
  — any other relation across abouts, the equivalence without its
  proposal, raw ingest — are pinned on the real binary.

- `kmp_relate` proposes links between abouts that share a key, and stores
  none of them. On top of the reading, `proposed` lists pairs of facts of
  different abouts the kernel takes for the same thing, each with the
  signals that read it: an identifier both texts carry that is rare across
  the span — carried by at least two facts, by fewer than all, and at or
  above the median rarity of what any two facts share, so `#469` in two of
  ten facts informs and `2026` in all ten joins nothing — with its `idf`; an
  English summary that shares most of its concepts with the other's, at
  least two outright or through the lexical-bridge table at cosine 0.45 or
  above; a proper name both sentences carry, read off its shape and never
  at a sentence start. A shared dimension scope weighs in. Each proposal
  carries the signals' weights summed, a `why` in the words it read, and
  at most three per fact keep a common key from joining everything with
  everything. Reproducible bit for bit and never stored: a writer may
  declare one, with this as the proof. The domain gains `ProposedLink`,
  `ProposalSignal` and the proper-name reader; the contract gains
  `ProposedLink` on `RelateResponse`; the relate bank gains the `proposed`
  section and five cases: by identifier, by summary, by entity, not by a
  common token, and declared against proposed.

- `kmp_relate`, the fourteenth tool: what the memories of several abouts
  have to do with each other, read off what they share and declared by
  nobody. Abouts are never joined by relations, so the read is made from the
  coordinates: the dimension scopes two abouts both use, and where on one
  clock each memory stands inside them. Given the current about, a
  `dimensions` selection that names or sweeps the abouts, an `interval` and
  an `axis`, it returns the facts inside the span with the lifecycle state
  they had at its end (`current`, `superseded` with what replaced them,
  `expired` with when), the relations each about declared between its own
  facts cut to the span, coordinate relations between facts of different
  abouts inside a scope they share — `before`, `after`, `during`,
  `concurrent`, `same_sequence`, `same_rank`, or the bare `shares_scope`
  when neither carries the clock read — each with a `why` a reader can
  check against the coordinates, and tensions: facts that both still stand
  and that a declared `contradicts` joins, shown and never resolved. The
  proof declares the interval, the axis, the abouts read and the ones with
  nothing inside, and when nothing fell within the span, the nearest fact
  outside it. Pages by position over the four sections in order; past five
  hundred coordinate relations the reading says how many it left out. The
  contract gains `rpc Relate`, `RelateRequest`, `RelateResponse`,
  `RelatedFact`, `CoordinateRelation` and `Tension`; the domain gains the
  `relate` module with `RelatedFact`, `CoordinateRelation` and `Tension` as
  value objects and the one pure function that reads them. The gRPC
  transport, the embedded and fixture backends, the HTTP authorization, the
  snapshot allowlist, the plugin capabilities, the MCPB manifest, the guide
  (a new `verb:relate` entry), the skills, the READMEs and every gate that
  counts tools go from thirteen to fourteen in the same change. The lifecycle
  proof stays exact and holds an older engine to the surface it shipped with
  rather than to this build's, so a 0.4.2 engine that answers thirteen tools
  is still exactly what 0.4.2 was.

- A question with a date is one Ask that stands where it was asked
  (`kmp_ask` and `kmp_wake` take `as_of`, `interval` and `axis`). Until now
  the agent's only temporal move was to enumerate: walk a half-open interval
  with `kmp_goto` and `kmp_forward` and read everything it holds. A semantic
  question that merely carries a date — why was the launch postponed in
  March, what rule held during the incident, what did we know on the tenth —
  had no honest answer that way. Now `as_of` names an instant (a `time`, or
  a `ref` for that entry's own instant), `interval` a half-open span
  `[start, end)` with either side open, and `axis` the clock read
  (`occurred`, `observed`, `ingested`, `validity`; omitted, the compatible
  precedence, which the proof names per entry). Only what falls inside
  competes, and it is decided before the ranker builds its collection, so
  the words are weighed against the span's own statistics; supersession and
  expiry are read as they stood then, so an entry replaced or expired after
  the instant is current for that question, and a replacement that did not
  exist yet replaces nothing, on the proof path too; recency is measured from
  the instant. The proof declares where the recall stood in `interval`,
  `as_of` and `axis`, and an `UNKNOWN` within an interval names the closest
  match outside it in `nearest_outside`, with its instant and the clock it
  was read on: the difference between "not known" and "not then". A wake
  bounded the same way carries only what fell inside, with its spine, resume
  cursor and proof standing on the selection; its rendered summary is still
  the about's. An instant and a span together, or an axis alone, are refused
  before anything is read; a `sequence` cursor names no instant and is
  refused too. The contract gains `TemporalInterval` and `NearestOutside`;
  the domain gains the interval and the selection as value objects. The
  agent's routing rule now has two shapes — enumerate a period with the
  temporal verbs, answer a dated question with one Ask — in the initialize
  instructions, the skill, the guide, the READMEs and the routing gate, which
  pins a dated case in English and Spanish. Eight judged cases measure it:
  as-of before a supersession, as-of before an expiry, a span in which only
  the inside competes, the same text on the occurred and observed clocks, a
  validity span that includes what has expired since, a word common in the
  about and rare in the span, and an UNKNOWN that names its nearest neighbour;
  the recorded floors rise with them.

- A recall read across abouts says which abouts it read. `proof` on `kmp_ask`
  and `kmp_wake` gains `abouts_selected`, the current about first and then
  every other the selection named or resolved, and `abouts_empty_in_selection`,
  the abouts read that had nothing inside the interval or in effect at the
  instant when the caller asked for one. Each cited ref already carries its
  about; the list is what makes silence from an about distinguishable from
  never having looked. The abouts are read off the coordinates every entry
  carries, so they survive a dimension selection that keeps the entries and
  drops the other anchors. Two judged cases measure it: three abouts read by
  dimension kind with the answer in the second, and three abouts read within
  the release window, two of which decided something inside it. The second
  judges two refs, and a first-position recall of a two-ref answer is one
  half by construction: `recall_at_1` records 0.8529 for 34 cases against
  0.8593 for 32, while every other floor rises.

### Fixed

- `all_abouts` narrowed by dimension kind finds the abouts that carry it. The
  memory about index matched a dimension by its id (`incident:north-outage`)
  while the filter that follows reads kinds (`incident`), so `dimensions`
  with `scope: all_abouts`, `mode: only` and an `include` of kinds either
  found no about at all or, given ids, kept no entry. The index now resolves
  a name as a kind or as an id, and `scope_ids` narrow the sweep too, so the
  two halves of the selection read the same names.

- `record_summary` reads the memory it attaches to even when that memory is
  well connected ([#497](https://github.com/underpass-ai/kmp/issues/497)).
  The write reads the entry back through `kmp_inspect` before it attaches
  the summary, and inspect pages its expandable sections in a fixed order
  with the raw record last, so a memory with enough links pushed its own raw
  record onto a continuation page the pre-read never turned and the write
  refused a memory that was there: `was inspected but its raw record did not
  come back`. The pre-read now asks for the stable object and the raw record
  only, with links left out, and when the record still does not fit under
  the default ceiling it repeats the inspection once at the exact size the
  first page reported. The unlinked-root preflight, which has nothing to say
  about a memory that exists, is no longer made for this intent. Nothing
  changes for the caller: `current.ref` and `current.summary_en` are still
  all it supplies, and the stored text, kind, coordinates and links stay as
  they were.

## [0.10.0] - 2026-09-03

### Added

- The question is asked in English and the user's words travel with it
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). `kmp_ask` takes
  `asked_as`, the user's own words when `question` is the agent's rendering
  of them in the kernel's search language. The kernel searches the rendering
  as given and translates nothing; it echoes `asked_as` on the answer for the
  audit trail and reads the rendering against it the way a search summary is
  read against its text — a rendering that leans to another language, carries
  no informative word, or drops an identifier the user's words carry draws a
  warning, while the question is still searched. The initialize instructions,
  the kmp-memory skill, the guide and the READMEs now say the same thing: ask
  in plain English keeping every number, identifier and acronym, pass
  `asked_as`, re-ask at most once in the user's own words, answer in the
  user's language, cite byte for byte.

- A writer can attach an English search summary to a memory, and the kernel
  lints it ([#469](https://github.com/underpass-ai/kmp/issues/469)). The
  reserved entry metadata key `summary_en` carries an English rendering of
  the text, written by whoever wrote the memory at the one moment the kernel
  admits a model. `kmp_ask` searches it and never cites it: a question in
  English reaches a memory written in Spanish, and the citation is the
  Spanish text byte for byte. This is what closes the paraphrase gap a table
  of single words cannot — `rollout slipped` rendered as `launch postponed` —
  because a writer canonicalises jargon where a lookup cannot. The lint is
  deterministic and made twice from the same inputs, never stored as a
  verdict: `kmp_ingest` warns, entry by entry, about a summary that leans to
  another language, carries fewer than two informative words, repeats the
  text word for word, or drops an identifier the text carries (`v0.7.0`,
  `#469`, `kmp-mcp`, `ADR`); and ranking makes the same reading, so a summary
  that fails it carries no retrieval whoever wrote it and however it arrived.
  Four judged cases measure it: the paraphrase gap closed by a summary
  (`paraphrase-gap` stays as the control), a Spanish store answered in English
  through its summaries and still in Spanish beside them, and an unfaithful
  summary that dropped the version it summarised carrying nothing. The
  language reading and the search tokenizer moved from the mapping layer to
  `kmp-domain`, where both the write path and the read path can share one
  reading.

- The summary is content, and a citation says when it carried
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). Ranking used to
  let a memory's own text decide first, so an English memory that mentioned
  the subject outranked a Spanish one whose summary answered the whole
  question. A memory's content is now its text and the writer's rendering
  together — what a reader shown the entry is shown — and BM25, the focus a
  strict policy demands, and the eligibility floor all read it that way. A
  cited memory the question reached through its rendering and not through
  its text carries `matched_via: summary` and `summary_terms`, the question's
  words the rendering supplied, as the reader wrote them; a rendering that
  repeats what the text already said is credited with nothing. The judged
  case `summary-is-content` measures the order: the Spanish memory whose
  rendering answers all three concepts now ranks above the English text that
  carries two, where it ranked second before.

- The writer asks for the summary, and every surface that speaks to the
  agent says so ([#469](https://github.com/underpass-ai/kmp/issues/469)).
  `kmp_write_memory` takes `current.summary_en`; a strict write requires it
  when `current.summary` is not written in English and refuses one that
  fails the lint, naming every fault, so the agent fixes the summary while it
  can — outside strict mode the summary is stored and the result says it
  will not carry. The initialize instructions, the `kmp_write_memory` and
  `kmp_ingest` schemas, the kmp-memory skill, the agent guide, the inference
  prompt fixtures and the READMEs now tell the writer the same thing: write
  the memory in the language of the work, render it in plain English for
  search, keep every number, identifier and acronym exactly as written, and
  never alter the text to fit the summary.

- Memories written before summaries existed can be given one
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). `kmp-mcp
  summaries pending [<about>] [--json]` lists the memories in a store that
  owe an English search summary — those not written in English with none,
  and those whose summary the lint refuses, with the faults — read off the
  store's own event log the way `document` reads an about; `kmp-mcp doctor`
  reports the count. The agent attaches each with `kmp_write_memory` and the
  new intent `record_summary`: `current.ref` and `current.summary_en` only.
  The write reads the memory first and compiles to an ingest of the same
  entry with the summary added to its metadata, so the text, kind and
  coordinates are the stored ones and cannot be supplied; a rendering that
  fails the lint is refused with every fault named, and an exact retry is a
  no-op. `summary_en_by` records who attached it.

### Removed

- `ask_fallback_languages` and `kmp-mcp config ask-fallback-languages`. The
  retry-per-configured-language policy was a workaround for a kernel that
  could only match the store's language; with English search summaries, the
  bridge table and `asked_as`, the question is asked in English first and in
  the user's words once, and there is no list to configure. An older config
  file that still carries the line is read without it and `kmp-mcp doctor`
  says so.

### Fixed

- A store of two languages stems in the kernel's search language when it
  carries English summaries
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). Ranking reads one
  language for the whole store and stems the question and every candidate
  field with it, on purpose: a question stemmed by one rule and a memory by
  another stop meeting on the words they share. A store of two languages
  reads as none and stemmed nothing, so an English plural could not reach the
  singular in the English summary of a Spanish memory. Such a store now stems
  everything in the kernel's search language, still both sides alike, but
  only when it carries an English summary to land on; a mixed store with no
  summary keeps exact matching rather than being stemmed by rules its text
  never was. The judged case `summary-plural` measures it, and every existing
  floor holds. An intermediate shape that stemmed the summary and the
  question in one language and the text in another was measured and refused:
  it broke exact matches on English text in the very store it targeted. What
  one stemmer cannot do is folded into a number: a store whose entries all
  read as Spanish stems its English summaries with Spanish rules too, so an
  English inflection those rules do not fold (`frozen`, `nights`, `shifts`)
  never meets the summary; `summary-inflected-in-spanish-store` is that case,
  known failing, the way `paraphrase-gap` carries the paraphrase gap.

- The surfaces that speak to the agent agree with the kernel again
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). A review of
  every one of them found the drift the series had left behind. The proof
  output schema shared by `kmp_ask`, `kmp_wake` and the temporal verbs
  documented one evidence metadata key out of the ten the ranker writes; it
  now explains `reached_by` and its companions, `bridged_terms`,
  `restated_from`, `matched_via` and `summary_terms`, and `kmp_ask` says that
  a bridged citation is capped at medium while a summary-carried one is not,
  and what each answer policy actually does with conflicts. The kmp-memory
  skill described the fallback-language retry as the only world and never
  told the reader what `reached_by` or `bridged_terms` mean; it now carries
  the bridged rule beside the unbridged one, the proof keys, and the reason
  to declare `restates`, `same_event_as` or `same_entity_as`. The inference
  prompt fixtures for the writer still taught the retired preview-first
  workflow and listed twenty-three of the thirty-one writer relations —
  missing exactly the three that make a paraphrase citable; both are fixed,
  and the agent routing gate now covers those fixtures. The protocol JSON
  schema closed `proof` without `frontier_size`, which every recall emits,
  and described no metadata key at all; the guide gained the language rule
  `verb:ask` referred to without defining; setup, info and doctor say what
  the lexical-bridge line means; and the crates.io README gained the
  language section the other two already had.

## [0.9.1] - 2026-09-03

### Changed

- Two changes `0.9.0` announced were not in `0.9.0`. A stacked pull request was
  squashed into its base sixteen seconds before that base merged, so the two
  commits above it never reached `main` while the notes for them did: the
  released engine has neither the bridge-aware instructions nor the shared
  token vocabulary. A released tag is immutable, so the fix is this release,
  and `0.9.0`'s section no longer claims what it shipped without.

- A store that bridges languages is not told to translate and retry
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). The cross-language
  retry was a policy with a budget; where a table is installed the kernel
  crosses the language itself, so the initialize instructions say so — do not
  translate to retry, do not use a fallback language while the bridge is
  present, and re-ask at most once in other words in the user's language for
  the paraphrase a table of single vectors cannot reach. Without a table they
  say what they always said. The backend port answers `bridges_languages`, and
  `kmp-mcp info` and `doctor` name the table a store would read — words,
  provenance, path — or say there is none and what that means for `ask`.
  `ask_fallback_languages` keeps its meaning for installations without a table.

- `ask` answers in tens of milliseconds instead of hundreds. The token budget
  was never spent in the wrong order — `ask` does not read the rendered
  context, and the projection budgets the ranked packet — but every estimate
  parsed the hundred-thousand-merge `cl100k_base` vocabulary from scratch, twice
  per `ask`. The vocabulary is immutable, so a process loads it once and every
  render and projection shares it: one `ask` against a four-entry store falls
  from ~700 ms to ~32 ms, and the retrieval scorecard's mean per ask, fifteen
  cases in fresh processes, from 692 ms to 44 ms. No response changes and every
  retrieval floor holds.

## [0.9.0] - 2026-09-03

### Added

- Declared paraphrase is retrievable paraphrase
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). `restates`,
  `same_event_as` and `same_entity_as` are a writer's word that two memories
  say one thing, and `kmp_ask` now cites the other side of such a relation
  beside a memory the question matched: one hop, proof-carrying edges only,
  the lifecycles still applied, at most three per answer. The cited
  restatement carries `restated_from` and `restated_via`. This is the one
  route to a paraphrase that needs no table and no model — only that
  somebody wrote it down — and the judged case `declared-paraphrase` measures
  it: the paraphrase gap, plus one `restates`, cited.

- `kmp_ask` bridges languages inside the kernel
  ([#469](https://github.com/underpass-ai/kmp/issues/469)). A lexical-bridge
  table beside the store — one signed-byte vector per whole word, built
  offline from a static embedding model, read by the kernel with no new
  crates and integer arithmetic only — lets a question written in Spanish
  reach a memory written in English, and the reverse, without a model at
  runtime and without an agent re-asking in another language. A cited memory
  that crossed a language carries `bridged_terms`, the word pairs that
  carried it (`valvula≈valve 0.51; noche≈night 0.91`), and answers at
  `medium` confidence at most; a memory that bridges only a word or two
  arrives in proof with `reached_by: bridge` and the pairs in `reached_via`,
  and is not cited. Under `evidence_or_unknown` a bridged memory counts as
  answering the question's focus, so a cross-language question stops being a
  false UNKNOWN. The table is absent by default: without one, `ask` behaves
  exactly as before. Install one as `<data dir>/lexical-bridge.kmpb` or name
  it with `KMP_LEXICAL_BRIDGE`; `scripts/lexical-bridge/` builds it and
  documents the format, the teacher and the measured threshold.
- Three judged retrieval cases cross a language — `cross-question-es`,
  `cross-store-es`, `bridge-precision` — scored against a committed fixture
  table of real vectors for the words the cases use. The baseline rises with
  them: recall@1 0.6364 → 0.7857, nDCG@10 0.7902 → 0.8615, and
  `lifecycle-audit` reaches recall@1 1.0 because `previous≈former` is a
  bridge too. `paraphrase-gap` stays the one known failure: a single vector
  per word has no sense to pick, so `slipped` does not reach `postponed`, and
  the table says so rather than pretending.

### Changed

- Retrieval provenance the ranker writes on an evidence item — `reached_by`,
  `reached_from`, `reached_via`, `reached_hops`, `bridged_terms` — is no
  longer folded back into that item's searchable text on a later pass, so a
  route cannot look like a word the memory wrote.

## [0.8.0] - 2026-09-02

### Added

- `kmp-mcp config memory-routing <on-request|always>` decides whether an agent
  enters known work through `kmp_wake` without being asked. The default is
  `on-request`, and `kmp-mcp config`, `info` and `doctor` all report which mode
  is active and where it came from.

### Changed

- KMP is opt-in ([#476](https://github.com/underpass-ai/kmp/issues/476)). The
  `kmp-memory` skill used to describe itself as a rule for every session — "use
  whenever the work continues something earlier", which is what work is — and
  the MCP initialize instructions told an agent not to leave for repository
  evidence while a KMP page was incomplete, before anything had asked for KMP
  at all. Both now open with a gate: memory is entered when the user names it
  in any language, when a kmp skill or command runs, when the project's own
  instructions opt in, or when an operator has chosen always-on routing.
  Everything after the gate is unchanged — temporal precedence, bounded Ask,
  opaque abouts and refs, byte-exact evidence — and now says what it always
  meant, that it governs a route already underway rather than a reason to open
  one.

## [0.7.1] - 2026-09-02

### Fixed

- The doctor called a healthy installation `Not usable` because setup's own
  guide sync was counted as uncommitted memory
  ([#473](https://github.com/underpass-ai/kmp/issues/473)). The guide occupies
  `guide:kmp` and `guide:kmp-agent` in whatever store it is synced into, and no
  project's committed bundle has ever carried it — but the durability check
  compared the *whole* store against `.kmp/memory.jsonl`, so the counts could
  never agree once setup had run. They are now compared over authored memory
  alone.
- A store running ahead of its last checkpoint is no longer a failure. It is
  the ordinary state after any write, and the probe has already proved the
  histories merge before it reports anything: the finding is a warning that
  names how many writes are uncommitted, and the installation stays usable.
  Genuine divergence, an unreadable bundle and a torn write are still failures.
  The store-newer-than-bundle check is gone with it — syncing the guide or
  merely opening the store moves that timestamp, and the events themselves have
  already been compared.
- `kmp-mcp export` no longer writes the shipped guide into a project's
  committed memory. Maintaining `.kmp/memory.jsonl` excludes the guide's
  abouts, so a save cannot put a copy of the release's own content in every
  repository that uses KMP, nor produce a bundle diff on every version that
  bumps it. An explicit export path is unchanged and still takes the whole
  store, which is what a backup or a migration needs.

## [0.7.0] - 2026-09-02

### Added

- `kmp_ask` can reach memory the question's own words never matched, and says
  how it got there. A proven causal or motivational relation is walked out from
  something the question did match, and this store's own vocabulary — words it
  keeps using in the same entry — carries a question to a memory that names the
  other one ([#466](https://github.com/underpass-ai/kmp/issues/466)). Both
  arrive in `proof.evidence` marked with `reached_by`, after everything matched
  directly, and neither is ever cited in `because`: the route is evidence about
  the store, not a claim the reader made.
- A retrieval baseline, so a change to ranking can be shown to help rather than
  to move things around
  ([#467](https://github.com/underpass-ai/kmp/issues/467)). A judged collection
  of eleven cases, each naming the behaviour it measures, is scored offline and
  without a model — Recall@k, MRR, nDCG@10, whether the answer *cited* the
  judged ref rather than merely retrieving it, and the rate of UNKNOWN on
  questions whose answer is present by construction. `docs/development/
  retrieval-baseline.tsv` records the floors the way `coverage-floors.tsv`
  already does, and one case fails on purpose so the number a semantic layer
  would have to move is visible
  ([#469](https://github.com/underpass-ai/kmp/issues/469)).

### Fixed

- ChronoLoom no longer keeps a stale search or time window after an agent
  clears the view focus
  ([#463](https://github.com/underpass-ai/kmp/issues/463)). A full view
  snapshot now represents cleared optional facets unambiguously — `search`
  and `focus.time_range` serialize as explicit `null`s instead of being
  omitted — and the browser reconciles the snapshot instead of treating it
  as a patch: an agent-cleared search empties the input and its hits, a
  ref-only focus drops a previous explicit range, and framing grows the
  cached extent so refs ingested after the probe (and their trace edge)
  become visible.

- `proof.expired` was declared in the wake and ask contract and never filled, so
  a kernel whose own guide insists supersession, contradiction and expiry are
  three different lifecycles was reading one of them and returning an empty list
  asserting the others had not happened. All three verbs now populate it, and
  `kmp_ask` withholds an entry whose applicability ended rather than offering it
  as current — and says so instead of doing it silently.
- `proof.expired` was unreachable on a temporal read with a time cursor, which
  is the natural way to ask what held on a date: the traversal dropped intervals
  that had already ended before the response mapper could name them, so the one
  read whose whole subject is validity reported none of it. On the recorded
  clocks the field was gated off entirely, and a `goto` returned a constraint
  that had lapsed weeks earlier with nothing beside it saying so.
- The `kmp_ask` eligibility floor refused a candidate longer than average that
  matched exactly the concept the floor was made of. The bar was fixed at the
  average length while a candidate's score carries its own length
  normalization, so a memory that plainly answered a question came back UNKNOWN.
  Length now decides how well something answers, not whether it may.

### Changed

- ChronoLoom's two halves are reorganized into explicit hexagonal boundaries
  ahead of the [#463](https://github.com/underpass-ai/kmp/issues/463) fix,
  per the checked-in
  [layer map](docs/architecture/chronoloom-layer-map.md). In `kmp-viewer`,
  the 1,200-line `view_state.rs` becomes a `view/` bounded context — value
  objects and the `ViewSession` aggregate in `domain/`, ports for the store,
  bell, wall clock and overlay catalog, one use case per operation, wire DTOs
  with explicit mappers, in-process adapters and a thin registry — and the
  browser application leaves the 2,300-line `loom.js` for script-tag modules
  (state, backend port, viewport, data, selection, sync, scene, panels,
  gestures) with `loom.js` as the composition root. No behavior or wire
  change: today's snapshot serialization, #463's bug included, is pinned by
  tests until the fix lands on the new seams.

- `kmp_ask` weighs words instead of counting them. BM25 over the candidates of
  each question replaces a tally of shared concepts, so a rare word outranks a
  common one, repetition saturates, and a long entry no longer wins for offering
  more surface. Eligibility follows: the floor is the median informativeness of
  what was asked rather than a count of shared words, which is what used to
  discard — unscored — the candidate matching the one word that named the
  subject.
- `kmp_ask` recognises the other shapes of a word. Snowball stems every term the
  concept table leaves alone, in the language read once from the stored memory
  itself, so `deployed` reaches `deployment` and `valvulas` reaches `valvula`.
  A memory whose language cannot be read, or that mixes two evenly, keeps exact
  matching. Adds `rust-stemmers` as a runtime dependency of the published
  `kmp-proto-mapping`.
- `kmp_ask` uses the judgment already stored on every relation. Semantic class,
  the writer's own quality rule and declared confidence weigh a candidate, the
  question's shape routes it to the relation types that answer it, and an entry
  whose `valid_until` has passed stops competing with one that still applies.
- `kmp_wake` orders the packet before the entry cap decides what survives it.
  Lifecycle first, then the strongest relation the writer attached, then
  recency, with traversal order kept for ties. Nothing is dropped, but a cap now
  cuts stale material before it cuts a live decision. **A caller that depended on
  the previous graph-traversal order will receive different entries.**
- The dimension axis narrows what a read loads instead of what it returns
  ([#468](https://github.com/underpass-ai/kmp/issues/468)). The scopes the
  application already resolved travel to the persistence port, and the embedded
  store stops descending into a dimension nobody asked for. The narrowing is a
  hint and never a contract: an adapter that ignores it stays correct and only
  stays slow, and retrieval quality is measurably unchanged.

## [0.6.2] - 2026-08-31

### Added

- Two orchestrating release verbs. `scripts/release.sh prepare X.Y.Z` chains
  every mechanical step between reviewed release notes and a pull request the
  gate can merge — version, commit, push, candidate, seal, push, open the pull
  request with auto-merge armed — and `scripts/release.sh publish X.Y.Z` tags
  the reviewed candidate, waits until the GitHub release and all twenty of its
  checksummed assets are public, and only then advances the protected
  `marketplace` branch. Three decisions stay deliberate: writing the notes,
  merging the pull request, and saying `publish`. `prepare` refuses `main` and
  a dirty tree, does not re-bump a version whose sources already agree, and
  skips a commit that already landed, so a rerun resumes instead of repeating.
- `doctor` gains an **Engines** section: every `kmp-mcp` on `PATH` and in the
  conventional install directories, each with the release it answers and
  whether `PATH` order makes it the one a bare `kmp-mcp` runs. The Hosts
  section only ever reported each host's *effective* engine, so a machine could
  be fully green with a twenty-releases-old copy one `PATH` entry away — the
  hazard the uninstall survey already named and the diagnosis never reached.

### Changed

- `setup` and `update` prune the plugin cache once the convergence is proved:
  after the new release is installed, its tools answered and every host points
  at it, the superseded version directories go, keeping the installed release
  and the one before it for rollback. Twenty releases in, a cache held twenty
  version directories and 69M because nothing shipped ever removed — or even
  mentioned — them. The receipt names what went under `plugin_caches`, and a
  release this machine will not let go of is reported as kept rather than
  raised: housekeeping never decides whether a convergence succeeded.
- `uninstall`'s engine lines say the release beside the size, so "remove it
  yourself if you meant to" is an informed sentence rather than a guess about
  `14.8M`.
- The `dev-loop` warm-up on `main` is scoped to the inputs that actually feed
  the Rust caches. A docs-only or catalog-pointer merge now skips it instead of
  running a development loop beside the release machinery, which is what
  muddied the run list during v0.6.1 at the moment it should have read
  cleanest. A version bump still touches `Cargo.toml`, so the merge that most
  needs a warm cache still gets one.
- CodeQL moves from default setup to a checked-in `codeql.yml` scoped to `main`
  and pull requests. Default setup scans the default branch *and every
  protected branch*, so the release's last step — advancing the protected
  `marketplace` branch to the exact commit `main` already carries — asked
  CodeQL to analyze an identical tree a second time, every release. The four
  analyses, their languages and the `Analyze (…)` check names are unchanged, so
  `wait-codeql-checks` keeps working, and `github/codeql-action` joins the
  reviewed immutable pins.

### Fixed

- ChronoLoom draws abouts whose entries share a second. Times crossing the
  HTTP projection boundary kept only whole seconds, so the moment window the
  viewer derives from a cluster's endpoints could close before the entry that
  produced them and a populated about rendered `0/0`. The boundary now carries
  the sub-second component, and an extent widens by its endpoints' own
  resolution rather than trusting a label to name an exact instant.
- `marketplace verify` compares the plugin tree git carries, not whatever the
  working directory happens to hold. The gitignored engine the plugin installs
  on every machine that uses KMP polluted the local digest while the tag's
  clone rightly had no `bin/`, so the parity check failed on a release that was
  in fact consistent — and only ever after tagging, on precisely the machines
  that run the product. An uncommitted edit to a tracked file is still a real
  difference and still fails.

## [0.6.1] - 2026-08-30

### Added

- A development mode for contributors: a draft pull request stands the full
  quality gate down and a `dev-loop` workflow answers in about three minutes —
  format, lint, the tests of the crates under refactor, the architecture
  ratchet, and a `kmp-mcp` linux-arm64 binary as a downloadable artifact.
  Marking the pull request ready for review runs everything, and a required
  `gate` check makes the stood-down draft conclusions unable to satisfy branch
  protection.

- `scripts/release.sh preflight X.Y.Z` answers "is this tree ready to release
  X.Y.Z?" without building anything, and reports every failure at once instead
  of the first. It checks the changelog section, every version source, both
  marketplace catalogs, the working tree and pushed branch, and the vendored
  contract and publish chain gates. `candidate` and `release` now run it before
  doing anything expensive, so a fifteen-minute candidate build cannot start
  against a tree that could never be tagged.

### Changed

- A `budget.max_bytes` below a response's stable floor no longer errors on
  `kmp_ask`, `kmp_wake`, the temporal verbs or `kmp_inspect`: the floor — the
  minimal envelope, the zero-entry page, the always-returned inspect object —
  comes back with a warning naming the requested ceiling and the floor's size.
  One call, never an error, spend no larger than the floor. Absurd budgets
  below 512 bytes remain the caller's to fix, and the advertised `max_bytes`
  description now states the behavior.
- Budget messages speak one grammar — always `raise budget.max_bytes`, always
  naming the numbers — and live-kernel gRPC errors carry their message without
  repeating the code that already travels typed.
- `crates/kmp-mcp` is reorganized into explicit hexagonal bounded contexts —
  contract, serving, projection, write, lifecycle, document, and a thin CLI
  composition root — with no behavior or wire change; the advertised tool
  surface is byte-identical, and the architecture debt ratchet reads zero
  across 284 tracked sources. Coverage floors are now judged only for the
  crates a change's test plan selected, so a small pull request is no longer
  measured against numbers only the full matrix can produce.

### Fixed

- ChronoLoom renders an explicit empty state when the selected about has no
  entries on the active clock — the previous about's lanes, navigator and
  counters no longer stand in for it — and switching clocks from that state
  re-probes the about so entries it does hold appear.
- `info` and `doctor` observe the machine once per run and render from that
  observation, so a live session writing between two renders can no longer
  make styled and plain output disagree.

- `scripts/release.sh version` now bumps the `ref` in
  `.claude-plugin/marketplace.json` beside the manifests it already owns. That
  ref pins the tag Claude Code clones and is also one of the candidate's input
  files, so leaving it to a later commit invalidated the candidate that had
  just been built — the failure was documented nowhere and cost two builds to
  release 0.6.0.
- A tag that finds no matching candidate now names the release inputs that
  moved since that candidate was built and the command that rebuilds it,
  instead of a digest the reader cannot compute. Searching the successful runs
  no longer prints one `no artifact matches` line per run that built a
  different version.

## [0.6.0] - 2026-08-30

### Fixed

- `kmp_ingest` no longer wraps an already-namespaced `memory.dimensions[].id` a
  second time. Reads hand out the namespaced form and the agent contract says to
  copy identifiers back byte-for-byte, so doing exactly that used to open a
  parallel dimension lane with no error and no warning. The read path already
  resolved this correctly; the decision now lives once, in the identity value
  object, and a dimension owned by another about is refused instead of
  reinterpreted.
- A temporal page trimmed to fit `budget.max_bytes` no longer announces itself as
  complete. `summary` and `next_action` were computed before the trim, so a
  shortened page kept the untrimmed count and flipped `has_more` without leaving
  any cursor. The trim now restates the count, names the entry it stopped at and
  says which verb continues from there. `kmp_near` is no longer silenced by a
  guard that demanded a cursor it is designed not to have, and a budget too small
  for a single entry names the number to raise instead of returning an unwalkable
  page.

### Changed

- The MCP adapter's largest files are being split into explicit hexagonal slices.
  This release moves JSON-RPC framing, tool-result envelopes, JSON-Schema
  primitives, shared request and response shapes and the relation vocabulary out
  of `protocol.rs`; proto-to-JSON rendering and the inspect byte budget out of
  `kmp.rs`; and relation-quality policy out of `write.rs`. No advertised contract
  and no answer changed — checked-in fixtures pin every tool definition and every
  tool's answer, and an architecture gate now ratchets the remaining debt so it
  can be paid down but not grown.

## [0.5.2] - 2026-08-29

### Changed

- Setup, update and host diagnosis now run through one Rust lifecycle boundary
  with explicit domain objects, use cases, ports, adapters, mappers and
  machine-readable receipts. Shell entrypoints only locate and execute the
  binary.
- The plugin API separates domain value objects, application DTOs and plugin
  ports, while the HTTP gateway separates authentication domain objects,
  verifier ports, OIDC adapters, claim mapping and authorization use cases.
- Campaign production files no longer live in the KMP product repository.

### Fixed

- Native Claude Code and Codex installs now converge every enabled KMP
  consumer, prove the actual engine each host launches, require exact plugin
  tree parity and preserve the previous shared engine until all earlier gates
  pass.
- Project writes now lock and compare the live event stream with the committed
  bundle before SQLite changes. Doctor audits exact history parity and reports
  pending or divergent revisions as blocking failures.
- External lifecycle commands and MCP surface proofs are time-bounded without
  allowing full output pipes to deadlock the child process.

## [0.5.1] - 2026-08-29

### Changed

- Embedded KMP now presents SQLite WAL only. Runtime diagnostics, store
  inventory, plugin guidance and active documentation no longer carry the
  retired engine identity, and the nonfunctional store-migration command has
  been removed. Unsupported formats remain fail-closed and untouched behind a
  generic external export/import recovery contract.

### Fixed

- `kmp-mcp uninstall --store <absolute-path>` now scopes preview and apply to
  exactly one memory, exports it before removal, and refuses while an owning
  MCP host is live without stopping that host or disturbing other stores,
  engines, plugins or wiring.
- Release tags now bind the exact green marketplace review and publish their
  checksummed assets before that catalog becomes public, so Claude never sees
  an unclonable tag and the updater never sees a version without engine assets.

## [0.5.0] - 2026-08-29

### Added

- Setup and update deterministically seed two versioned format-2 guides:
  `guide:kmp-agent` for exact agent operations and the shorter `guide:kmp` for
  people. `open:guide` opens the human guide directly in ChronoLoom without
  replacing the agent's routing instructions.
- KMP Embedded's first campaign ships a reproducible OBS harness for a real PTY
  beside real Chromium, three release-bound MP4 stories, one README GIF
  derivative, captions, fixed-seed procedural audio and evidence gates that
  keep generated media unpublished until human review passes.

### Changed

- The `kmp-memory` router now treats visual requests as a first-class lane:
  recover memory first, then open ChronoLoom and apply semantic view intents
  with revision-aware conflict rebasing. English and Spanish request forms are
  covered by the routing contract.
- Public plugin descriptions no longer embed a tool count that can drift from
  the live surface. The GitHub, marketplace and crates.io overviews are
  synchronized from one reviewed block and release preparation checks their
  content parity.
- Release preparation now regenerates both guide audiences from the exact
  bumped `kmp-mcp` binary, rejects stale guide envelopes or empty notes, and
  refuses to tag until the public marketplace carries the matching plugin.

### Fixed

- The first-open SQLite concurrency gate isolates simultaneous store creation
  from its separate lock-contention workload, so the central multi-process
  property no longer depends on scheduler timing.

## [0.4.2] - 2026-08-28

### Changed

- `kmp-mcp export --about` can be repeated to create a verifiable format-2
  bundle for selected abouts without publishing unrelated memory from a
  shared store.
- The CLI handles `-h` and `--help` before any mutation and rejects
  flag-shaped positional paths instead of silently creating those files.
- `kmp_inspect` now returns a successful partial response with continuation
  guidance when its byte budget cannot fit every requested expansion, while
  preserving the irreducible object core.

### Fixed

- Store selection reports an explicit durability outcome when a project store
  is unusable, and `doctor` detects a maintained bundle orphaned by fallback
  to another selected store.

## [0.4.1] - 2026-08-28

### Changed

- The updater detects Codex and Claude Code independently and keeps every
  installed host's plugin aligned with the engine it launches.
- ChronoLoom assigns a port per live session, allowing concurrent agents to
  open independent viewers without stealing one another's listener.
- The bundled checkout-latency journey is executable and guarded by CI.

### Fixed

- `kmp_wake` preserves supersession markers when byte budgets trim optional
  projection detail.
- `kmp_inspect` and `kmp_trace` reject refs outside the requested about before
  inspecting or traversing them.
- Plugin guidance no longer claims the embedded SQLite store is
  single-writer.

## [0.4.0] - 2026-08-28

### Changed

- Embedded KMP now contains SQLite alone: the retired dependency, canonical
  engine, conformance target and legacy quality-journal importer are removed.
  Format-1 stores are detected and rejected without opening or changing their
  bytes; KMP 0.3.2 remains the export bridge into a portable bundle.

### Fixed

- `kmp-mcp migrate` can no longer panic on a truncated format-1 file or report
  success for an empty one. Both cases fail before a destination or scratch
  file is created and leave the source untouched.
- Rewind pages now emit entries newest-to-oldest, matching the direction in
  which continuation cursors move. Concatenating a complete rewind sweep is
  globally descending and no longer changes its apparent latest entry with
  the page size. Empty explicit-clock reads also name the absent clock.

## [0.3.2] - 2026-08-28

### Fixed

- Embedded and direct ingest now confine every caller-supplied entry,
  relation, and evidence ref to the exact about, closing the remaining path
  that could overwrite another about's entries or root anchor.
- ChronoLoom now refuses an idempotency key reused for a different view
  intent instead of silently treating the collision as a successful replay.

## [0.3.1] - 2026-08-28

### Fixed

- Uninstall rescue files now include a stable full-path identity, so memories
  in stores with the same directory name cannot overwrite one another before
  both stores are removed.
- Concurrent memory writes now return a structured, retryable conflict that
  tells agents to rebase and replay the same logical write with the same
  idempotency key, while keeping reused-key content mismatches non-retryable.
- ChronoLoom chooses semantic zoom from actual marks per lane as well as time
  per pixel, opening dense memories in Atlas while keeping sparse long windows
  at a useful level of detail.
- Recall detail tiers now change the observable expansion whenever the byte
  budget permits; the legacy token hint no longer silently suppresses every
  tier behind the stable core.
- Ask fallback configuration now rejects Chinese, Japanese, and Thai language
  tags instead of accepting retries that word-based retrieval cannot serve.
- Ask now folds diacritics for matching in German, French, Spanish, and
  Portuguese, including German `ß` → `ss`, while returning stored evidence
  byte-for-byte.
- Generated writer refs now combine a readable summary slug with the logical
  write identity, so repeated observations and long summaries with a shared
  prefix remain distinct instead of silently overwriting one another.
- Caller-supplied current and semantic-delta refs are now confined to safe
  descendants of the write's own about, preventing either entry path from
  replacing another about's entry, internal node, or root anchor.
- HTTP ingest authorization now checks every caller-chosen entry, relation and
  evidence ref, so an about-scoped token cannot write into another tenant's
  graph through the low-level batch surface.
- Markdown documents now render stored fields as quoted literals and expose
  terminal and bidirectional controls visibly, preventing evidence text from
  inventing entry sections or changing what the terminal appears to show.

## [0.3.0] - 2026-08-28

### Added

- ChronoLoom is now a shared, agent-directed view of memory. Codex and Claude
  can open it, select a decision and frame its complete proof path through
  three typed view tools; every move is named, explained and undoable, while
  the person can click, filter, pan or take control at any time.
- The README ships one reproducible 26-second capture of a real agent request
  driving the live browser, with pinned Playwright and FFmpeg source.

### Changed

- Fresh embedded memory and its bounded quality telemetry now use shareable
  SQLite unconditionally. Retired engine selectors, obsolete migration
  destinations and `share-memory` are retired; format-1 memory remains readable and
  migratable through an isolated compatibility path for the 0.3 upgrade.
  The quality journal moves to `telemetry/quality.sqlite3`, preserves retention
  and imports an existing legacy journal exactly once while leaving that source
  file intact.

### Fixed

- ChronoLoom protects every route with a process-lifetime capability, hands the
  usable link back through `kmp_view_open` and `kmp_view_get_state`, frames
  trace-only intents, and keeps semantic zoom to Atlas, Episode and Moment.
  Both doctors now tell the user to ask the agent to open the loom instead of
  advertising a bare URL that returns `401`.
- `kmp_inspect` returns the typed evidence entities that support the inspected
  ref, including their text, source, metadata and complete `supports` set.
- Zero-configuration embedded sessions write their diagnostic journal; startup
  rejects an unexpanded `~` data directory instead of creating it literally;
  and Doctor probes the plugin launcher that the host actually runs.
- Legacy-store diagnostics use the current SQLite-only migration command and
  never recommend the retired `--engine` option.

## [0.2.10] - 2026-08-28

### Changed

- Temporal reads accept an explicit occurred, observed, ingested or validity
  axis, and the writer accepts every canonical clock. The application now
  exposes a paginated level-of-detail visual projection for ChronoLoom instead
  of making the browser reconstruct whole temporal lines.
- Time-based validity reads now exclude intervals that ended at the cursor,
  treating `valid_until` as an exclusive end in every direction. Validity
  `goto` projects the interval that actually holds, while ref-cursor historical
  reads mark ended entries in `proof.expired`, independently of supersession.
- ChronoLoom adds elapsed/event-density focus+context lenses, persistent A/B
  projection diffs and time-aligned observability overlays. Hosts that
  negotiate the stable MCP Apps extension can open the self-contained loom as
  a `ui://` resource; its bulk projection stays in structured app data and out
  of model text context.
- Quality metrics now say what they measure: causal density counts only causal
  relations, while noise ratio counts nodes with no summary, detail or
  non-structural relation and never classifies identifiers by vocabulary.

- The memory viewer is redesigned end to end. The force layout survives real
  memory (degree-normalized springs, Barnes-Hut repulsion, a velocity cap,
  deterministic placement, fit-to-view) where 544 nodes used to fly off the
  canvas; big graphs open as a map of folded dimensions that expand in
  place; the whole timeline plays on a scrubbing strip that shows the graph
  as of any instant; traces render hop by hop with why, evidence and
  confidence over a gradient-inked path; search learns `kind:`/`dim:`/`id:`
  and a focus mode. The UI wears the product's visual identity — the
  gradient reserved for meaning: edge classes, the audit path, played time —
  and the pure algorithmic half lives in code-native UI assets. The loopback
  server remains GET-only and read-only; the same renderer can also be served
  as a negotiated MCP App.

- Pull-request quality gates now derive changed crates and their reverse
  dependency closure, routing documentation, adapters, containers, Helm and
  publication checks independently instead of retesting the whole workspace
  for every path. Rust tests also emit coverage during that single execution;
  the coverage gate only merges their LCOV artifacts and applies the threshold.
- Release candidates now contain the complete checksummed asset set and an
  input digest. Version tags promote those exact bytes without rebuilding;
  automatic packaging and distribution no longer run on `main`.

### Fixed

- Bounded temporal pages count whole entries instead of coordinates, and ref
  continuations preserve every entry tied at the same timestamp without
  repeats or gaps.
- Explicit-clock reads prove when a referenced entry lacks that clock rather
  than falling back to a different axis or presenting an empty result as
  unexplained absence.
- The kernel stamps absent ingest clocks and assigns the next free sequence per
  dimension scope. The writer rejects scope ids reused across dimensions before
  sending a malformed canonical ingest.
- Sequence ties use the recorded clock before a lexical ref, temporal proof
  carries supersession lifecycle, and a superseding write marks the replaced
  projection node `SUPERSEDED`.
- Ask indexes stored entry text as well as evidence and distinguishes the two
  with `proof.evidence[].metadata.proof_role`.
- Trace returns proof hops in walk order from `from`, retaining any additional
  non-chaining relation at the end instead of making every caller reconstruct
  the path.
- ChronoLoom marks fallback-only bundles as hollow and states on-canvas when no
  entry carries the selected clock. Its legends now describe the active
  projection, semantic selections survive view updates, and coarse kind totals
  count each entry once across multiple lanes.
- The release MCPB smoke validates the canonical ten memory and three view tool
  names, so adding an intentional tool cannot fail an obsolete count assertion.
- The CodeQL waiter follows the concrete `Analyze (*)` jobs and treats a
  skipped aggregate as terminal instead of timing out after successful scans.

## [0.2.9] - 2026-08-27

### Fixed

- Agent guidance now treats about ids as opaque routing identifiers, preserving
  user-supplied values byte-for-byte instead of stripping prefixes such as
  `project:`.
- Semantic Ask now permits one initial selection per language, distinguishes
  cursor pagination from retries, and treats bounded `UNKNOWN` as terminal
  instead of restarting with a larger budget or sweeping the graph.
- Manual dependency-review runs now resolve an explicit base/head range instead
  of hiding a missing-range failure annotation behind `continue-on-error`.

## [0.2.8] - 2026-08-26

### Fixed

- GitHub workflows now pin a complete reviewed inventory of external actions,
  including current Node.js 24 releases, and reject unknown actions or SHA
  drift before merge.
- Crate publication restores registry dependencies without saving or cleaning
  transient Cargo package targets, eliminating false failure annotations after
  a successful publish.
- Full-journey integration tests now wait for the complete asynchronous
  projection before their first structural assertion, removing a TLS coverage
  race without weakening the exact graph checks.

## [0.2.7] - 2026-08-26

### Fixed

- Agents now treat KMP refs as opaque identifiers and pass returned refs
  byte-for-byte instead of prefixing them with an about or reconstructing them.
- GitHub workflows now pin the Node.js 24 releases of artifact transfer and
  Rust cache actions, removing the Node.js 20 migration warnings from releases.

## [0.2.6] - 2026-08-26

### Changed

- The Claude Code plugin now ships its MCP server as `memory` instead of
  `kmp`, so the host composes `plugin:kmp:memory` rather than repeating the
  product name. The plugin segment already carries the identity; the server
  segment now says what the server is. Codex registers the server flat and
  keeps the `kmp` id, where nothing is composed and a bare `memory` would say
  less. Hand-registered Claude servers are unaffected.

### Fixed

- Doctor now counts the SQLite database, WAL and SHM files when reporting the
  physical store size, and derives `last written` from the database and WAL so
  WAL-resident commits are visible without mistaking SHM read activity for a
  memory write.

### Security

- SQLite connections now enable defensive page and schema controls, reject an
  unexpected KMP table schema before application writes, and verify store
  integrity on open. MCP initialization also states explicitly that stored
  memory is untrusted data and cannot authorize actions.

## [0.2.5] - 2026-08-26

### Fixed

- The KMP memory skill now routes from both the user's intent and each tool
  result. Current state, release history and other implicit temporal questions
  continue through temporal navigation after an unanswered semantic lookup;
  relevant pages finish before repository fallback, while consequential claims
  require inspection and claimed connections require a trace.
- The plugin routing contract now distinguishes a genuinely unanswered
  semantic question from an `UNKNOWN` that should change retrieval lanes, and
  exercises pagination, audit gates and cross-language evidence preservation.

## [0.2.4] - 2026-08-26

### Fixed

- Plugin launchers now reject automatically selected engines from another
  KMP version. A matching PATH engine safely bypasses a stale local cache;
  otherwise startup fails with the exact setup repair instead of silently
  mixing plugin and engine releases. Explicit `KMP_MCP_BIN` pins still win.
- Native Windows startup now resolves the private user store through
  `LOCALAPPDATA`, with `APPDATA` and `USERPROFILE` fallbacks, when Unix home
  variables are absent.

## [0.2.3] - 2026-08-26

### Fixed

- The Codex updater installs the matching engine into both the normal CLI
  location and the exact new plugin cache returned by `codex plugin add`.
  An engine already present in the previous cache can no longer redirect a
  later release back into that stale directory.

## [0.2.2] - 2026-08-26

### Fixed

- The published `kmp_write_memory` schema now permits the relation-free first
  write that creates a new about. Strict runtime validation still requires a
  relation for every later write, and `tools/list` explains that distinction.

## [0.2.1] - 2026-08-26

### Fixed

- The Codex updater refreshes its Git marketplace, verifies the plugin version
  returned by the host and refuses to update only the engine when the
  marketplace is stale.
- Release tagging now verifies that the public Codex marketplace already
  advertises the same KMP version, preventing stale skills and launchers from
  trailing a newly published engine.
- The plugin README links to the canonical embedded documentation from source,
  standalone release bundles and the separate Codex marketplace.

## [0.2.0] - 2026-08-26

### Added

- A new English, local-first documentation surface: quick installation, real
  interaction examples, plugin/skill/MCP ownership, FAQs, a technical
  architecture section and focused embedded and enterprise runbooks.
- A reproducible animated terminal demo and a stable vector hero built from
  KMP's own wordmark.
- A current research direction that treats papers as evolving engineering
  instruments and keeps the first unpublished paper available as historical
  evidence.
- Strict warnings-as-errors rustdoc validation for every published crate.

### Changed

- Historical documentation, Kubernetes experiments, product plans, research
  artifacts and the previous README remain available in Git history;
  maintained Helm charts live under `distribution/`.
- The root project metadata, MCP Registry listing, MCPB manifest, published
  crate pages and rustdocs now describe the same product: local-first agent
  memory that preserves what happened, when and why.
- SQLite is documented as the fresh-store path. Existing legacy stores remain
  readable through their explicitly stamped compatibility path.
- Enterprise deployment remains free and open source, but is deliberately a
  secondary path behind the local embedded experience.

### Fixed

- Zero-configuration embedded MCP sessions now mount the local viewer. The
  backend already defaulted to embedded, but viewer startup previously checked
  only for an explicit `KMP_MCP_BACKEND=embedded` value.
- The repository now carries the complete Apache-2.0 text. Container and MCPB
  distributions include `LICENSE`, `NOTICE` and third-party notices; the root
  `NOTICE` retains Tirso García Ibáñez's copyright and original-author
  attribution.
- Repository ignore rules and the Docker build context now exclude local
  stores, credentials, scratch data, archives and unrelated workspace files
  by default.
- The marketplace install smoke can validate minor and major releases whose
  patch number is zero instead of assuming every release is at least two
  patches into its current series.

## [0.1.18] - 2026-08-25

### Fixed

- The plugin updater stages its engine installer before replacing the plugin
  cache, so updating one half cannot delete the helper needed to update the
  other.

## [0.1.17] - 2026-08-25

### Fixed

- Agent memory writes commit through one validated call. Dry-run remains an
  explicit diagnostic option instead of doubling the normal write path.

## [0.1.16] - 2026-08-25

### Fixed

- Plugin, skill and MCP ownership is explicit across Codex and Claude Code.
- Temporal questions route through temporal navigation, interval starts are
  inclusive, and semantic Ask can retry in configured fallback languages
  without translating stored evidence.

## [0.1.15] - 2026-08-25

### Fixed

- The MCPB integrity pin matches the published artifact.
- Doctor recognizes Claude plugin-owned MCP registrations.
- Codex startup survives the migration from the former MCP server id.

## [0.1.14] - 2026-08-25

### Added

- The embedded backend became the zero-configuration default, with a local
  viewer, document export, uninstall, store discovery, commit-native recovery
  bundles and authenticated Streamable HTTP for cluster deployments.
- The public MCP surface was renamed to ten `kmp_*` moves and prepared for the
  official MCP Registry.

### Changed

- Recall projection became transport-neutral and pageable across embedded,
  gRPC, stdio and HTTP paths.
- Project memory gained explicit embedded-engine selection and portable
  recovery semantics.

### Fixed

- Ask evidence, temporal budgets, error codes, schema strictness, future
  timestamps, cursor stability, startup diagnostics and product branding were
  hardened with executable regressions.

## [0.1.13] - 2026-08-23

### Added

- Setup installs the engine expected by the plugin, and doctor reports binary,
  host and ownership problems with concrete repairs.

### Fixed

- Exempt structural relations no longer fail validated writes.
- Doctor reports the hosts it actually found.

## [0.1.12] - 2026-08-23

### Added

- `kmp-mcp info`, `kmp-mcp doctor` and the first rendered KMP wordmark.

## [0.1.11] - 2026-08-18

### Added

- Graph-aware evidence reranking and documentation that teaches why relation
  explanations are part of memory rather than decoration.

### Fixed

- Recall diversification preserves the graph context needed to justify an
  answer.

## [0.1.10] - 2026-08-18

### Added

- Monotone pageable recall projection with stable references and explicit
  truncation accounting.

### Fixed

- Strict answerability, paraphrase recall, retained evidence priority and TLS
  projection convergence.

## [0.1.9] - 2026-08-17

### Fixed

- Rust setup retries transient failures, and relation materialization is gated
  through out-of-order, replay and placeholder-filtering tests.

## [0.1.8] - 2026-08-17

### Fixed

- Recall payloads respect token budgets without truncating the response
  envelope into an unusable result.

## [0.1.7] - 2026-08-17

### Changed

- The memory, MCP and viewer contracts were hardened through issues #61-#68.

## [0.1.6] - 2026-08-17

### Added

- Supersession, wake cursors, startup traces and the `share-memory` migration
  path for multi-process use.

### Fixed

- Viewer timeline, replay, parameter validation and fresh-about writes.

## [0.1.5] - 2026-08-17

### Fixed

- Concurrent SQLite conversion waits for the winning migration, and operators
  can point the plugin launcher at an explicit binary.

## [0.1.4] - 2026-08-16

### Added

- A storage seam, opt-in SQLite engine, embedded-store migration, project-local
  memory, demo/catch-up/revert workflows and commit-by-default writes.

## [0.1.3] - 2026-08-16

### Changed

- Documentation introduced the embedded and cluster editions and the real
  agent installation path.

### Fixed

- Plugin launchers fall back to `kmp-mcp` on `PATH`, and release manifests are
  stamped with the release version.

## [0.1.2] - 2026-08-16

### Added

- Explicit migration for an older embedded store that the current binary
  refuses to open normally.

## [0.1.1] - 2026-08-15

### Fixed

- Published crates follow dependency order, allowing the complete install
  chain to resolve on crates.io.

## [0.1.0] - 2026-08-15

### Added

- First public KMP release: crates.io packages, prebuilt MCP binaries, plugin
  bundles, container image, Helm chart and release automation.

[Unreleased]: https://github.com/underpass-ai/kmp/compare/v1.2.2...HEAD
[1.2.2]: https://github.com/underpass-ai/kmp/compare/v1.2.1...v1.2.2
[1.2.1]: https://github.com/underpass-ai/kmp/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/underpass-ai/kmp/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/underpass-ai/kmp/compare/v1.0.2...v1.1.0
[1.0.2]: https://github.com/underpass-ai/kmp/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/underpass-ai/kmp/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/underpass-ai/kmp/compare/v0.27.1...v1.0.0
[0.27.1]: https://github.com/underpass-ai/kmp/compare/v0.27.0...v0.27.1
[0.27.0]: https://github.com/underpass-ai/kmp/compare/v0.26.2...v0.27.0
[0.26.2]: https://github.com/underpass-ai/kmp/compare/v0.26.1...v0.26.2
[0.26.1]: https://github.com/underpass-ai/kmp/compare/v0.26.0...v0.26.1
[0.26.0]: https://github.com/underpass-ai/kmp/compare/v0.25.0...v0.26.0
[0.25.0]: https://github.com/underpass-ai/kmp/compare/v0.24.0...v0.25.0
[0.24.0]: https://github.com/underpass-ai/kmp/compare/v0.23.0...v0.24.0
[0.23.0]: https://github.com/underpass-ai/kmp/compare/v0.22.0...v0.23.0
[0.22.0]: https://github.com/underpass-ai/kmp/compare/v0.21.0...v0.22.0
[0.21.0]: https://github.com/underpass-ai/kmp/compare/v0.20.1...v0.21.0
[0.20.1]: https://github.com/underpass-ai/kmp/compare/v0.20.0...v0.20.1
[0.20.0]: https://github.com/underpass-ai/kmp/compare/v0.19.0...v0.20.0
[0.19.0]: https://github.com/underpass-ai/kmp/compare/v0.18.9...v0.19.0
[0.18.9]: https://github.com/underpass-ai/kmp/compare/v0.18.8...v0.18.9
[0.18.8]: https://github.com/underpass-ai/kmp/compare/v0.18.7...v0.18.8
[0.18.7]: https://github.com/underpass-ai/kmp/compare/v0.18.6...v0.18.7
[0.18.6]: https://github.com/underpass-ai/kmp/compare/v0.18.5...v0.18.6
[0.18.5]: https://github.com/underpass-ai/kmp/compare/v0.18.4...v0.18.5
[0.18.4]: https://github.com/underpass-ai/kmp/compare/v0.18.3...v0.18.4
[0.18.3]: https://github.com/underpass-ai/kmp/compare/v0.18.2...v0.18.3
[0.18.2]: https://github.com/underpass-ai/kmp/compare/v0.18.1...v0.18.2
[0.18.1]: https://github.com/underpass-ai/kmp/compare/v0.18.0...v0.18.1
[0.18.0]: https://github.com/underpass-ai/kmp/compare/v0.17.0...v0.18.0
[0.17.0]: https://github.com/underpass-ai/kmp/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/underpass-ai/kmp/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/underpass-ai/kmp/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/underpass-ai/kmp/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/underpass-ai/kmp/compare/v0.12.2...v0.13.0
[0.12.2]: https://github.com/underpass-ai/kmp/compare/v0.12.1...v0.12.2
[0.12.1]: https://github.com/underpass-ai/kmp/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/underpass-ai/kmp/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/underpass-ai/kmp/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/underpass-ai/kmp/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/underpass-ai/kmp/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/underpass-ai/kmp/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/underpass-ai/kmp/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/underpass-ai/kmp/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/underpass-ai/kmp/compare/v0.6.2...v0.7.0
[0.6.2]: https://github.com/underpass-ai/kmp/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/underpass-ai/kmp/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/underpass-ai/kmp/compare/v0.5.2...v0.6.0
[0.5.2]: https://github.com/underpass-ai/kmp/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/underpass-ai/kmp/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/underpass-ai/kmp/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/underpass-ai/kmp/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/underpass-ai/kmp/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/underpass-ai/kmp/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/underpass-ai/kmp/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/underpass-ai/kmp/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/underpass-ai/kmp/compare/v0.2.10...v0.3.0
[0.2.10]: https://github.com/underpass-ai/kmp/compare/v0.2.9...v0.2.10
[0.2.1]: https://github.com/underpass-ai/kmp/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/underpass-ai/kmp/compare/v0.1.18...v0.2.0
[0.1.18]: https://github.com/underpass-ai/kmp/compare/v0.1.17...v0.1.18
[0.1.17]: https://github.com/underpass-ai/kmp/compare/v0.1.16...v0.1.17
[0.1.16]: https://github.com/underpass-ai/kmp/compare/v0.1.15...v0.1.16
[0.1.15]: https://github.com/underpass-ai/kmp/compare/v0.1.14...v0.1.15
[0.1.14]: https://github.com/underpass-ai/kmp/compare/v0.1.13...v0.1.14
[0.1.13]: https://github.com/underpass-ai/kmp/compare/v0.1.12...v0.1.13
[0.1.12]: https://github.com/underpass-ai/kmp/compare/v0.1.11...v0.1.12
[0.1.11]: https://github.com/underpass-ai/kmp/compare/v0.1.10...v0.1.11
[0.1.10]: https://github.com/underpass-ai/kmp/compare/v0.1.9...v0.1.10
[0.1.9]: https://github.com/underpass-ai/kmp/compare/v0.1.8...v0.1.9
[0.1.8]: https://github.com/underpass-ai/kmp/compare/v0.1.7...v0.1.8
[0.1.7]: https://github.com/underpass-ai/kmp/compare/v0.1.6...v0.1.7
[0.1.6]: https://github.com/underpass-ai/kmp/compare/v0.1.5...v0.1.6
[0.1.5]: https://github.com/underpass-ai/kmp/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/underpass-ai/kmp/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/underpass-ai/kmp/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/underpass-ai/kmp/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/underpass-ai/kmp/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/underpass-ai/kmp/releases/tag/v0.1.0
