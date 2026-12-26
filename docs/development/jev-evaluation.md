# TypeSafe Jev with KMP: judged evaluation

This measures what Jev adds to KMP on a corpus whose answers a reader wrote
before any run:

- `kmp_curate` review: the relations it finds and types, and the declared
  relations it doubts;
- the `apply` pre-write check;
- where `kmp_ask` puts the answer, with and without re-ranking.

## How to run it

```bash
bash scripts/ci/jev-baseline.sh
```

The scorecard (`crates/kmp-testkit/src/bin/jev_kmp_scorecard.rs`) seeds three
stores in process from `crates/kmp-testkit/judged/jev_cases.json`:

- one without Jev;
- one with `typesafe.json`;
- one with `typesafe.json` and `rerank.json`.

It answers every judgement from `crates/kmp-testkit/judged/jev.cassette.json`.
With no key and no network, a judgement that was never recorded fails the
run instead of being guessed. Floors are in `jev-baseline.tsv`. A number may
rise freely; lowering one is a reviewed change that says why.

To measure a new model, a new prompt or a corpus change, record again with a
real key:

```bash
set -a; . ~/.config/typesafe.env; set +a
KMP_TYPESAFE_CASSETTE_MODE=record JEV_BASELINE=write bash scripts/ci/jev-baseline.sh
```

Recording goes through `KMP_TYPESAFE_CASSETTE` and
`KMP_TYPESAFE_CASSETTE_MODE=record|replay`, which wrap the store's TypeSafe
judgement model. They are for evaluation only: a release binary carries them
only when built with `--features eval-hooks` (debug builds, which
`jev-baseline.sh` runs, always do). The cassette holds requests' digests and
Jev's answers, never a key.

## The corpus

There are two cases. The first, `payments-platform`, is a bilingual journal
of a payments platform across `service:billing` (English) and `service:pagos`
(Spanish): 33 facts and 9 declared relations. It is described below. The
second, `atlas-large`, is a project store of about 300 facts (`project:atlas`)
with deliberate lexical traps: answers phrased in other words than the
question, a relation hidden among noise, a reversed declaration and a reversed
pre-write item.

- **Missing relations (8):** a status update, a replacement rule, a real
  contradiction, a support, a causal decision, a paraphrase that shares no
  word with its pair, and two English–Spanish equivalences. Each lists the
  types a reader accepts.
- **Distractors (4):** pairs that share a version number, a person, a cluster
  name or an incident id without being related.
- **Declared relations:** 4 sound ones. 5 planted bad ones:
  - a contradiction declared as `supports`;
  - an absurd `why`;
  - a causal link with no cause;
  - a `supersedes` in the wrong direction;
  - a Spanish contradiction declared as `supports`.
- **Pre-write checks (5):** three sound whys, and two that support nothing.
- **Asks (8):** lexical questions, paraphrases and cross-language questions,
  each with the memories that answer it.

## Decision: incorporate or drop, piece by piece

Each piece is judged on three things:

- **Quality:** does it get more right?
- **Agent load:** how many tokens the calling LLM reads and writes to reach
  the same outcome. This is what makes KMP cheaper for the people who use
  it.
- **Jev cost:** Jev's tokens, dollars and latency.

The rule is the one agreed on 2026-09-25: whatever does not improve is
considered for removal. All figures come from `jev-1.13.0`:

- the judged corpus: two cases, 33 and 315 facts, recorded three times;
- the 35 independent retrieval cases that already existed;
- a copy of a real 307-fact store, for Ask only. Numbers only: its content
  is private and is not committed.

Economics use Jev at $0.042 per million input tokens and, for the calling
LLM, $3 per million input tokens (a Sonnet-class price), at about 4 bytes
per token. At $15 per million the LLM side is five times larger, and every
saving below grows with it.

| Piece | Quality | Agent load | Jev cost | Verdict |
|---|---|---|---|---|
| `kmp_curate` review: Jev pairing and typing | Finds 11/11 missing relations against 7/11 with kernel pairs alone; 8/11 typed as a reader accepts; 4/4 distractors rejected. The same in 3 samples. | Curating the corpus by hand through `kmp_relate` means reading 132 KB (~33k tokens). `kmp_curate` without Jev: 25.6 KB. With Jev: 12.6 KB (~3.2k tokens). | 67k tokens for the whole corpus: $0.003. | **Keep.** About 10× less reading than by hand, half of curate without Jev, and more found. On the corpus: ~$0.099 of LLM reading by hand against ~$0.010 + $0.003. |
| Audit of stored relations (`suspect`) | 3/4 planted bad flagged, no false alarm, sound declarations left alone. The same in 3 samples. | The agent reads a handful of flagged items instead of every declaration. | Part of the review request. | **Keep.** Its miss is the reversed `supersedes`, below. |
| Direction question in the audit | Adds nothing: 0.75 with or without it, in all 3 samples. With the author's why, Jev follows the why (a reversed pair went from 0.01 to 0.86 "forward"). Without the why, the batch still read reversed replacements as forward. | None. | Extra questions per audit. | **Removed** from the audit. |
| Direction question in the pre-write check | Catches the reversed `updates_state` a writer was about to commit: 7/8 right against 6/8 without it, in all 3 samples. | Avoids writing, and later repairing, a relation the wrong way round. | Included in the pre-write request (about 2k tokens). | **Keep**, without the why, with dated texts. |
| Pre-write check | 7/8 right: absurd whys held back, sound ones written. | Prevents a bad write that would cost a review and a supersede later. | About 2k tokens per apply: < $0.0001. | **Keep.** |
| Dates in front of fact texts | Needed for the pre-write direction. Typing moved both ways when they were added. | None. | None. | **Keep.** Replacements and updates cannot be judged without time. |
| Ask re-ranking, narrow pool (40 whole passages) | Independent cases: top-1 0.843 → 0.900, top-5 0.943 → 1.000, MRR 0.907 → 0.964. Trap corpus: MRR 0.19 → 0.92–0.94 (3 samples). Real store: no change (0.625). | Responses grow about 9% (the rescue is appended). It saves a follow-up ask each time it rescues a miss: 2 of 35 independent cases, most trap cases. Roughly neutral on tokens where the lexical ranker is already right; a clear saving where it is not. | About 400 tokens per ask on small stores and 6k on a 315-fact store: $0.00002–$0.00025. About +0.5 s on small stores and +4.5 s on the real store. | **Keep as opt-in.** |
| Ask re-ranking, wide pool (400 excerpts of 300 characters) | Real store: reaches an answer the narrow pool never listed (MRR 0.625 → 0.688). Elsewhere equal to narrow, within noise. | +14% bytes on the real store. | About +5 s per ask on the real store. | **Keep as the configuration for large stores.** It is the only arm that helped where the lexical ranker fails. Latency is the price. |

| Focused `kmp_wake` (`wake-focus.json`, intent-driven) | Required memories delivered: 15/15 against 14/15 plain. Plain lost the one in the other about. The same in 3 samples. | First-page bytes over 6 intents fall from 49.9 KB to 36.4 KB (−27%); on the 318-fact store −30 to −45% per wake. | Part of the 30 passage calls of the run. About 7k tokens per wake: $0.0003. | **Keep as opt-in.** Less for the agent to read, and nothing required lost. Caveat: in this corpus the required memories are the ones wake already favours (decisions with relations), so plain wake competes on its best ground. |
| Relations proposed after a write (`write-relations.json`, `kmp_curate` `focus`) | The partner a reader expected is proposed for 11/11 new facts, against 7/11 from kernel pairs alone. Distractors proposed: 0/4, against 3/4 from the kernel. Typed as a reader accepts: 7/11. Through `kmp_write_memory`, 2/2 writes got their partner. The same in 3 samples. | The agent does not read its about to find partners. Each fact gets about 1.5 proposals in 1.1 KB, and a write's answer grows by about 1.2 KB, against 133 KB to find them through `kmp_relate`. | About 3.6k tokens per write on a small about, 26k on 318 facts: $0.0002–$0.0011. | **Keep as opt-in.** Few proposals, compact, none of them distractors. The type is right 64% of the time, so the agent confirms it in its own why before declaring it. |
| Summary meaning (`kmp_summaries_audit`, with `typesafe.json`) | Unfaithful English summaries that clear the lint ("all"→"some", "daily"→"weekly", a negation dropped): 3/3 flagged against 0/3 by the audit alone. Faithful ones left alone: 4/4. The same in 3 samples. | The agent does not reread every memory to find the summary that lies: only the flagged ones need a new rendering. | 894 tokens for 7 summaries, about 130 each: $0.00004 per page. | **Keep.** It catches what the audit says it cannot see, at almost no cost. |
| Labels (`kmp_curate mode: labels`) | A value under a key its about uses, for current facts that lack one: 6/6 right, in 3 samples. The one fact that fits no value (an SMS vendor decision against component values) was given one in every sample (0/1). | The agent does not read the label catalogue and every labelled fact to choose a value: it confirms a proposal and applies it with `kmp_relabel`. | About 1.4k tokens for 7 facts: $0.00006. | **Keep.** Right where a value fits. The agent must still reject a proposal for a fact that fits none. |
| Whole paths (`kmp_curate mode: paths`) | Paths found: 4/5 against 0/5 over declared relations alone (3/5 before the goal-less search asked through what it had kept). Proposed steps right: 81–87% (3 samples). The misses: a valid direct step shorter than the reader's gold (left as a miss, not re-judged), and a chain that walked a planted bad declaration. With the walk audited (below), no returned path walks a planted bad declaration; the one avoided is bad (1/1). | An answer is about 2.2 KB per search, against reading the selection through `kmp_relate` (133 KB) to trace it by hand. | About 14k tokens per search with a goal: $0.0006. A goal-less search asks up to two more rounds of about 21k tokens each ($0.0009 each). The audit adds 2 requests and 1.6k tokens over the corpus. | **Keep.** Paths the graph does not hold yet appear, and every proposed step can be declared through `apply`. The walk is audited. |

**Overall: incorporate Jev.** `kmp_curate` is where it pays most clearly: less
reading for the agent, more relations found, and a cost in fractions of a
cent. Ask re-ranking earns its place where the lexical ranker misses
(paraphrases, cross-language questions, large stores). It stays opt-in
because it adds latency and bytes to every Ask.

### How wake focus and paths work

- **Wake focus.** When the caller states an `intent` and the store has
  `wake-focus.json` (`{"pool_size": 400, "excerpt_chars": 300}`) beside
  `typesafe.json`, Jev reads every admitted evidence entry. For each it
  answers whether the entry matters for resuming that work. The packet keeps
  the entries at 0.5 or above, best first, and reports the rest as withheld.
  The focus is frozen per intent, pool and model for continuation pages.
  With no intent, the wake is the ordinary one.
- **Paths.** Jev reads the whole selection, one about or several, and keeps
  what lies on the way from `from` to `to` (up to 120 facts). Among those it
  picks each fact's direct consequence and direct cause, up to two of each at
  probability 0.3 or above. The steps are typed, joined to the declared
  relations, and searched: fewest hops, then fewest proposed steps, with up
  to three alternatives. With no `to`, the search returns the longest chains
  from `from`.

  Without a goal, the first round keeps only what Jev ties to the start.
  A consequence of a consequence does not name the start and falls short:
  g32, the loyalty discount after the churn, scored 0.49 against a line of
  0.5. Up to two more rounds therefore ask, without the start, whether each
  remaining fact happened because of, or in response to, a fact already
  kept. Asking again "through what was kept" while still anchored on the
  start left g32 at 0.47. Asked about what was kept, it scored 0.85. A
  step Jev types as no relation is dropped: the third round let in an
  unrelated fact, and only an untyped step joined it.

  With a goal, the facts asked about are only those within two steps of
  either end, or of what is already kept, over kernel pairs and declared
  relations; when the graph links nothing there, the whole selection is
  asked. On the corpus this kept every path found and cut the Jev tokens of
  the goal searches by 43% (57k to 33k; one search went from 20.9k to 1.7k).
  Proposed steps right rose from 83% to 94% (3 samples). Without a goal the
  same filter lost the g30 chain, whose next step the graph does not link
  yet, so goal-less searches still ask about everything.

  The declared relations a result walks are then audited. Jev asks whether
  each one's why and evidence hold, the same support question as the review.
  Any below 0.3 is left out and the search runs again, up to three rounds.
  Only walked declarations are asked, so the audit costs one small request
  per round. The answer lists them under `avoided`. On the corpus, the
  goal-less chain from g30 stopped walking the planted `g05 chosen_because
  g08`. `proposed_hops_right` went from 9/11 to 17/21 because the returned
  alternatives are now proposed chains instead of that declaration. The new
  steps are 8/10 right, so the floor was lowered for that reason and not for
  a worse judge.

  Asking for the cause as well as the consequence, and keeping a second
  choice, took paths found from 1/5 to 3/5 with no loss in step precision.

  **Corridor (P11, DESIGN L7, 27 Sept 2026).** With a goal, the facts asked
  about are now the corridor between the ends: the facts within four hops of
  either end over kernel pairs and declared relations, nearest to both ends
  first (d_f + d_b), then by the ends' rarer words (BM25), at most 22 besides
  the ends; when nothing links near either end, the 22 facts sharing most of
  the ends' words stand in. Each fact's next-step choices offer at most eight
  neighbours (linked facts first, then shared words) instead of every other
  fact, and a proposed step is typed only when it can lie on a walk from the
  start to the goal within `max_hops`. The kernel proposes pairs only among
  the corridor's candidates (four declared hops of either end and the 64 facts
  sharing most of the ends' words), and a search without Jev proposes none,
  since it walks declared relations alone. Three samples with the real Jev on
  the judged corpus: the goal searches cost 3.4k–3.6k Jev tokens on average
  (8.2k before; g30 → g32 from 22.4k to 3.5k–4.4k; the largest, b01 → p11,
  stays at 5.2k because its corridor equals the old filter), paths found 0.8
  in all three, paths clean 1.0, avoided bad 1.0, proposed steps right
  0.9412, 0.9412 and 0.95: in two samples g31 scored 0.49 in the corridor
  against 0.54 over the whole selection, so g30 → g32 returned one path and
  not the second, which was all right hops. The goal-less search is
  unchanged. At synth 10^4 without Jev a goal search went from 18.7 s and
  3.6 GB to 0.73 s and 0.35 GB with the same answer. `curate.json`
  `"paths_corridor": "off"` restores the old filter.

  The corridor is **on by default** (decision of 28 Sept 2026): Jev tokens
  −58 % per goal search and a goal search at 10^4 from 19 s to 0.73 s were
  judged worth the cost in `proposed_hops_right`, so the baseline gates the
  corridor arm at 0.9411 (a reviewed lowering from 0.95, written in
  `jev-baseline.tsv`). `KMP_EVAL_PATHS_CORRIDOR=off bash
  scripts/ci/jev-baseline.sh` still measures the old filter for reference.

### Tools behind these numbers

- `bash scripts/ci/jev-baseline.sh`: the judged corpus, replayed from its
  cassette, with the columns above and the agent-load comparison.
- `bash scripts/eval/jev-book-second-pass.sh`: the verdict book (P5). Runs the
  judged corpus and the retrieval rerank arms twice over the same books, the
  second time behind an empty cassette, and fails unless the second pass
  sends no request and reads the same answers.
- `bash scripts/eval/jev-samples.sh N`: records N independent samples and
  prints the mean and range of every metric. Jev is not deterministic, so
  repeated identical requests move choice probabilities by a few hundredths.
- `RETRIEVAL_RERANK=narrow|wide RETRIEVAL_MAX_ENTRIES=n` on
  `retrieval_kmp_scorecard`: the independent retrieval cases with
  re-ranking. The arm reports without gating, and it is answered from
  `crates/kmp-testkit/judged/retrieval.jev.cassette.json`.
- `KMP_EVAL_PARTNER_FACTS=n` with `jev_review_probe <cases.json>`: the
  review without `focus` alone, seeded and called as the scorecard does it,
  one JSON line per case with every missing item and Jev's usage. `n` is the
  largest about whose orphans get a Jev partner choice (default 60).

## jev-1.14.0 (2026-11-21, three recorded samples of each model)

The pin moved from `jev-1.13.0` to `jev-1.14.0`. Both models were recorded
the same day, three independent samples each, so the version change is not
confused with day-to-day drift. Sample 1 of 1.14 is the committed cassette;
it was chosen before any score was read. The committed columns are replays;
the sample columns are the recording runs themselves (the committed 1.14
sample replays to the same numbers).

**The guarded floors that moved** (`jev-baseline.tsv`; the other 24 of its
37 rows are equal in all seven columns: the committed 1.13 cassette and six
samples recorded today):

| Metric (floor) | 1.13 committed | 1.13 today, s1/s2/s3 | 1.14, s1 (committed)/s2/s3 |
|---|---|---|---|
| `proposed_hops_right` (0.9411) | 0.9412 | 0.9412 / 0.9500 / 0.9500 | **0.9130** / 0.9474 / 0.9375 |
| `write_typed_with_jev` (0.6363) | 0.6364 | 0.6364 in each | 0.7273 in each |
| `labels_none_kept` (0.0000) | 0.0000 | 0.0000 in each | 1.0000 in each |
| `ask_mrr_rerank` (0.9375) | 0.9375 | 0.9375 / **0.8750** / 0.9375 | 0.9375 in each |
| `ask_top5_rerank` (1.0000) | 1.0000 | 1.0000 / **0.9375** / 1.0000 | 1.0000 in each |
| `missing_found` (1.0000) | 1.0000 | 1.0000 in each | 1.0000 / 1.0000 / **0.8182** |
| `missing_found_by_jev` (0.3636) | 0.3636 | 0.3636 in each | 0.3636 / 0.3636 / **0.2727** |
| `missing_typed` (0.7272) | 0.7273 | 0.7273 in each | 0.7273 / 0.7273 / 0.7778 |
| `suspect_recall` (0.7500) | 0.7500 | 0.7500 in each | 0.7500 / 0.8750 / **0.6250** |
| `precheck_available` (1.0000) | 1.0000 | 1.0000 in each | 1.0000 / 1.0000 / **0.8750** |
| `precheck_right` (0.8750) | 0.8750 | 0.8750 in each | 0.8750 / 0.8750 / **0.8571** |
| `precheck_right_no_direction` (0.7500) | 0.7500 | 0.7500 in each | 0.7500 / 0.7500 / **0.7143** |
| `path_found_with_jev` (0.8000) | 0.8000 | 0.8000 in each | 0.8000 / 0.8000 / **0.6000** |

The committed 1.14 sample broke one floor, `proposed_hops_right`. The
floors were then changed as a reviewed change (2026-11-21, decided by the
maintainer's delegate, to be ratified by the maintainer):

- `proposed_hops_right` 0.9411 → 0.9130, the committed sample's value. The
  model changed to `jev-1.14.0`. Over three same-day samples per model the
  row is 0.913 / 0.947 / 0.9375 on 1.14 against 0.941 / 0.95 / 0.95 on 1.13.
  The committed sample was chosen before any score was read. Its one extra
  wrong hop, `p01 → b06` at 0.33, sits just over the `STEP_AT` 0.3 line,
  which was never tuned. The old floor had no margin over a single sample
  (16 right of 17).
- Raised, because all three 1.14 samples are above the old floor:
  `write_typed_with_jev` 0.6363 → 0.7272 and `labels_none_kept` 0 → 1. No
  other row meets that rule; none else changed.
- The corridor-off reference arm (`KMP_EVAL_PATHS_CORRIDOR=off`) scores
  `proposed_hops_right` 0.9000 on 1.14 (1.13: 0.9500). The floor gates the
  default arm, with the corridor on; read against it, the reference arm
  falls under 0.9130. It stays a reference measurement and was not used to
  set the floor.
- Known limits of this change: the ask-judge (P10) and write-expansion
  (P15) thresholds were not re-verified on 1.14; sample 3 of 1.14 fell
  under eight floors for a cause not traced (below); the 1.14 price comes
  from third-party listings.

A 1.13 sample recorded today breaks two
floors too (`ask_*_rerank` in s2), so a single sample of either model can
fall under a floor. Floors broken per sample: 1.13 today 0 / 2 / 0; 1.14
1 / 0 / 8.

The 35 retrieval cases with re-ranking (narrow and wide) give the same
answer, case by case, in all seven columns: MRR 0.9643, R@1 0.900, R@5 1.000.

**What flips, case by case** (1.13 committed vs 1.14, with how many of the
three 1.14 samples agree):

- Missing-relation typing, 3/3: `replacement` b12→b13 goes from
  `supersedes` (accepted) to `contradicts` (not accepted); `paraphrase`
  b01→b16 from `answers` (not accepted) to `supports` (accepted; in s3
  the pair is not proposed at all);
  `causal-decision` from `triggers` to `chosen_because` (both accepted).
  `missing_typed` does not move.
- Label proposal on `project:atlas:g04`, 3/3: 1.13 proposed
  `component=operations` where the reader says none; 1.14 proposes nothing.
- Write-time partners: the same partners are found with fewer proposals
  per fact (for example b01→b03 among 2 instead of 3), and the share typed
  as a reader accepts rises to 0.7273.
- Paths, every proposed hop checked against the gold edges:

  | Run | right / proposed | wrong hops |
  |---|---|---|
  | 1.13 committed, s1 | 16 / 17 | `b02 → b03` (0.54, 0.56) |
  | 1.13 s2, s3 | 19 / 20 | `b02 → b03` (0.54, 0.63) |
  | 1.14 s1 (committed) | 21 / 23 | `b02 → b03` (0.62), `p01 → b06` `same_event_as` (0.33) |
  | 1.14 s2 | 18 / 19 | `b02 → b03` (0.63) |
  | 1.14 s3 | 15 / 16 | `b02 → b03` (0.65) |

  The wrong direct hop `b02 → b03` is the same in every run of both models.
  The extra wrong hop that puts the committed sample under its floor,
  `p01 → b06`, scored 0.33, just over the `STEP_AT` 0.3 line, and comes
  with a third route the other samples do not take: a probability crossing
  the step line, not a different ranking of the right hops. The
  denominators move because 1.14 returns more or fewer routes. In the
  corridor search g30 → g32, 1.14 judges `g30 → g31` at 0.50–0.54 and
  returns the second route through it in all three samples (the September
  1.13 samples had it at 0.49, under the 0.5 line; the committed 1.13
  cassette returns one route). 1.14 also types `g30 → g05` as
  `follows`/`triggers` at 0.43–0.48 where 1.13 said `contributes_to` at
  0.99, which lowers the routes' confidence without changing their hops.
- Sample 3 only: the review did not propose two gold pairs, payments
  `paraphrase` b01–b16 (a Jev partner choice not made) and atlas `cause`
  g03–g13 (a kernel pair), so the pre-write check of g03–g13 had nothing to
  check. Its path search b01 → p11 found no route; in s1 and s2 that route's
  steps scored 0.34–0.43, near the step line, so a crossing is the likely
  cause (not verified). It did not happen in s1, s2 or any 1.13 run.

**Thresholds tuned on 1.13 probabilities.** None was retuned.

- Margin gate (`MARGIN_TENTHS` 0, P9): the rule was "gated equals ungated in
  every sample". On 1.14 it holds in all three samples: the 16 trap asks
  (narrow and wide) and the 35 retrieval cases score the same with the gate
  and with `KMP_EVAL_RERANK_MARGIN=off`. The gate reads BM25, not Jev.
- The shipped confidence calibration was measured with Jev off and its rules
  read counts and flags only: it does not depend on Jev.
- The curate lines (0.3 doubt, 0.7 retype, 0.5 partner, 0.3 path step) were
  never tuned. The step line is the one 1.14 sits on (above).
- Ask-judge `veto_at` 0.9 / `margin_tenths` 20 (P10) and write-expansion
  `accept_at` 0.5 (P15) were fixed on the development corpora (synth,
  retrieval 53, negatives). Those corpora were not re-recorded here; both
  stay unverified on 1.14.
- The partner cap (120, up to 512) and the corridor were chosen on cost; the
  corridor's floor is the `proposed_hops_right` row above.

**Latency and tokens.** Measured through the release binary over stdio
(the bench's judged ports, record mode, `kmp_judgement` lines that reached
the provider; two alternating rounds of each model):

| | evaluations | ms p50 | ms p95 | input tokens per request, mean |
|---|---|---|---|---|
| `jev-1.13.0` | 150 | 149 | 213 | 2,812 |
| `jev-1.14.0` | 147 | 153 | 213 | 2,846 |

Recording everything (six scorecard samples, the margin and corridor arms,
four latency rounds) cost at least 4.08 M input tokens, about 0.17 USD at
the listed price. The count adds the cassette entries and the latency
lines; a request asked twice before its first answer was kept is counted
once by a cassette, so the figure is a lower bound.

The guarded retrieval cases (false answer, stale serve, high confidence)
are not part of the re-ranking arms, so no guard figure with Jev exists
for either model; their floors hold without Jev.

## The questions to TypeSafe's guide (2026-11-21, `jev-1.14.0`)

Every site's questions were held to TypeSafe's official skill (0.6.2): a
companion yes/no instead of a `none` option, described options, content
names instead of positional ones, one judgement per noul with a concrete
`false`, facts KMP knows stated as named fields (which of two memories was
recorded first), and a reading in code with an explicit unsettled row
(yes ≥ 0.7, no ≤ 0.3). The owner asked for the guide's form by default; a
point kept its old form only when the new one was detectably worse.

**How it was decided** (pre-registered before each site's first call;
evidence in `artifacts/kmp-1.0-2026-11-20/jev-sites/`): old and new form
asked on the same items, three fresh samples each, the modal answer per
item; tuning = the judged corpora and synth-v1 seed 7 (which had shaped
earlier wording), held-out = synth-v1 seeds 53, 59, 61 (10^4, multi) and
planted sets built by code from them (labels, summaries, expansions, wake
intents). Only relation episodes a person can judge from the text were used
(`chain`, `supersession-declared`, hub notes, distractors). The held-out set
decides: the new form ships unless it is right on fewer items with an exact
McNemar p < 0.05, or makes more false proposals with p < 0.10. Pools and
shortlists were Python approximations of KMP's, and the bodies were rebuilt
in Python and proven against recorded cassette keys.

| Site, point | Held-out, old → new (n) | Decision |
|---|---|---|
| typing (review, focus, write, path steps): described options, companion, `order`, state `{}` | right 105 → 183 of 240 (p < 1e-6); false proposals 3 → 0 of 75 | new |
| support noul: `criteria` | false doubts 0 → 7 of 60 (p = 0.016), all bare causal whys | **old** (no criteria) |
| support noul: `order`, `relation_means`, state `{}` | right 75 → 74 of 105 (p = 1.0); false doubts 0 → 0 | new |
| best type / retype: no `none`, no why, gate on probability | right 60 → 71 of 105 (p = 0.007); false retypes 0 → 2 of 60 (p = 0.5) | new |
| pre-write direction: named options, companion, `order` | right 136 → 148 of 150 (p = 0.004) | new |
| lifecycle: described options, same-thing companion, `order` | right 145 → 133 of 210 (p = 0.31); false proposals 50 → 2 of 120 at the 0.7 line | new form; companion line 0.5 (the owner's choice, below) |
| partner round: content keys, companion, gate on probability (seed 53) | right 75 → 78 of 95 (p = 0.68); false 11 → 10 | new |
| focus / write partner noul: criteria, 0.7 line (seed 53) | facts right 12 → 13 of 13; non-gold pairs over the line 18 → 9 of 645 | new (n small) |
| paths on-the-way: criteria, kept unless no | right 212 → 210 of 216 (p = 0.73); non-chain kept 2 → 0 | new |
| paths steps, every fact offered (goal-less) | right 288 → 286 of 288 (p = 0.5); wrong steps 4 → 1 | new |
| paths steps over a corridor (≤ 8 offered, companion over the walk) | right 382 → 360 of 396 (p = 0.0009); wrong 16 → 35 (p = 0.005) | **old** |
| labels: companion instead of `none` | right 183 → 143 of 324 (p < 0.001) | **old** |
| labels: gate on probability (old form) | right 183 → 203 (p = 0.0001); false 1 → 4 of 117 (p = 0.25) | new |
| confirm filter (off by default): criteria, 0.7 | 21 → 21 (judged only) | new |
| rerank: `{user_question}`, criteria noul, unsettled kept below | gold first 68 → 71 of 81 (p = 0.45); negatives with a kept passage 4 → 3 of 21 | new |
| doubt band: the same wording, veto unchanged | non-answers vetoed 137 → 149 of 168 (p = 0.002); false vetoes 0 → 0 of 72 | new |
| wake focus: named state, criteria, unsettled kept | required kept 191 → 216 of 226; non-required kept 247 → 252 of 1,790 (p = 0.0625) | **old** (guard rule) |
| summaries: three nouls, criteria, unsettled flagged | unfaithful flagged 84 → 84 of 84; faithful flagged 37 → 1 of 42 | new |
| expansions: two nouls with the 0.3 no-line | good kept 114 → 97 of 170 (p = 0.005) | **old line** |
| expansions: two nouls with the single 0.5 cut | good kept 114 → 115; bad kept 0 → 1 of 169 | new |

Gating on `confidence` versus the chosen option's probability, at the same
line, on the same answers: labels differ on 71 of 972 gated answers
(probability right on 64, confidence on 7); best type on 0–2; the partner
round on 4 of 204 (probability right on 3). Previous probe F2: 7–17 %.

**Two results the owner should weigh.**
- Lifecycle passes the rule because its false proposals collapse (50 → 2
  of 120), but at the guide's 0.7 line it finds only 15 of 90 real held-out
  supersessions, against 75. The same-thing companion reads unsettled
  (median 0.53) on "same setting, new value" pairs, so the 0.7 line
  withdraws them. A re-read of the same answers after the fact found 52/90
  with 15/120 false at a 0.5 line. **The line was chosen by the owner on
  21 Nov 2026 between three measured options** (the old form, the new form
  at 0.7, the new form at 0.5): the companion's line is 0.5. Between the
  guide's lines, an unsettled pair at 0.5 or above is proposed and one below
  0.5 is withdrawn (`lifecycle_plan.rs`, `SAME_AT`). Because 0.5 came from
  looking at the held-out set, it was confirmed on fresh synth-v1 seeds 67,
  71 and 73, used for nothing else (210 pairs: 90 real supersessions, 120
  novel; same item builder and gold; three samples; the strict and middle
  rows read the same new-form answers):

  | Form | Supersessions found (of 90) | False proposals (of 120) | Right (of 210) | McNemar vs old |
  |---|---|---|---|---|
  | old (choice with `novel`) | 68 (75.6 %) | 47 (39.2 %) | 141 | — |
  | new, companion ≥ 0.7 | 18 (20.0 %) | 3 (2.5 %) | 135 | p = 0.62 |
  | **new, companion ≥ 0.5 (shipped)** | **50 (55.6 %)** | **14 (11.7 %)** | **156** | p = 0.11 |

  Per sample, the 0.5 line found 51 / 48 / 50 with 13 / 13 / 16 false. The
  question is unchanged, so recorded verdicts stay valid; only the reading
  moved. Lifecycle is off by default.
- Wake keeps its old form only on the pre-registered guard alpha: the new
  form kept 25 more of 226 required passages and 5 more of 1,790 planted
  non-required ones.

**Cost.** Input tokens per request, old → new (live, held-out): typing
×2.7, pre-write check ×1.8, lifecycle ×2.0, steps ×2.0, on-the-way ×1.3,
focus ×1.26, partner round ×2.1 (the companion doubles the questions),
rerank +34 %, summaries ×3.3, expansions ×2.2. Most of it is the criteria
text, billed once per question. Latency p50 per request moves by 0–40 ms
(about 170–230 ms).

**Not measured at n ≥ 100:** the focus noul (13 facts, 645 pairs), the
confirm filter (21, judged only), the partner round (95 orphans, one seed),
wake intents (63; the unit is the passage).

**The judged corpus, re-recorded** (`jev.cassette.json` is new-form sample
1, chosen before any score was read; samples 2 and 3 recorded the same day;
the old-form columns are the three 1.14 samples of the pin move). Rows that
moved, old s1/s2/s3 → new s1/s2/s3:

| Metric (floor before → after) | Old form | New form |
|---|---|---|
| `missing_typed` (0.7272 → 0.8181) | 0.7273 / 0.7273 / 0.7778 | 0.9091 / 0.9091 / 0.8182 |
| `suspect_recall` (0.7500 → 0.8750) | 0.7500 / 0.8750 / 0.6250 | 0.8750 in each |
| `proposed_hops_right` (0.9130 → 0.9473) | 0.9130 / 0.9474 / 0.9375 | 0.9474 / 0.9474 / 0.9500 |
| `write_typed_with_jev` (0.7272 → 0.8181) | 0.7273 in each | 0.9091 / 0.8182 / 0.9091 |
| `precheck_right_no_direction` (0.7500) | 0.7500 / 0.7500 / 0.7143 | 0.7500 / 0.7500 / 0.8750 |
| `missing_found`, `precheck_available`, `path_found_with_jev` | sample 3 under the floor | at the floor in each |

No floor falls in any new-form sample; the four raised rows are those
where all three exceed the old floor. Every other row is equal in all six
columns. The 35 retrieval cases with re-ranking (narrow and wide) give MRR
0.9643, R@1 0.900, R@5 1.000 in every sample, as before. A judged sample
costs about 0.78 M input tokens (0.44 M in the old form, +76 %), about
0.033 USD.

Byte fidelity of the Python bodies the decisions were measured on: the 8
pre-write checks, the judged summaries and 10 re-rank requests rebuild to
keys of the new cassettes; the labels request, the six focused-wake pools
and three corridor step rounds are byte-identical to the old cassette's
(those sites kept their form). Spend for the whole change: about 21.4 M
input tokens, 0.90 USD, ledger in the evidence directory.

## The cascade (P9, 2026-09-27, three recorded samples)

Hypotheses and thresholds were registered before the second and third
samples were recorded. Sample 1 is the committed cassette, filled with what
the new requests needed; samples 2 and 3 were recorded afresh. Every figure
below is a replay without network.

**Margin gate on Ask re-ranking (DESIGN L4 4c).** An Ask whose first eligible
candidate leads the second by at least `margin_tenths` tenths of a content
BM25 point, with `High` confidence, sends no request. The threshold is the
lowest of {0, 10, 20, 30, 50, 80, 120, 200} at which every re-ranked metric
equals the ungated arm in all three samples. Every threshold did, so it is
0:

| Corpus (arm) | Metric, gated = ungated | Asks judged, off → τ=0 | Jev tokens, off → τ=0 |
|---|---|---|---|
| 35 retrieval cases (narrow, wide) | MRR 0.9643, R@1 0.900, R@5 1.000 | 35 → 9 | 13,556 → 3,785 (−72%) |
| 16 trap asks (narrow) | MRR 0.9375, top-5 1.000 | 16 → 14 | 30,962 → 27,366 (−12%) |
| 16 trap asks (wide) | MRR 0.9375, top-5 1.000 | 16 → 14 | 125,554 → 121,958 (−3%) |

Each skipped Ask also saves the judge's latency (+0.5 s on small stores,
+4.5 s on the real store, measured earlier). The trap asks are the case the
gate cannot help: the lexical ranker misses them, so their confidence is
rarely high. The gate does not apply to wake focus, which keeps a set rather
than a first answer. On the real store re-ranking stays off.

**Shortlisted partners after a write (4e).** Jev reads each new fact against
the facts that share a hard anchor with it and its 40 best BM25 matches,
instead of the whole about; an about of at most 40 other facts is still read
whole and in the same order, so the payments case sends the same requests
as before.

| | Before | After (samples 1 / 2 / 3) |
|---|---|---|
| Partner found, with Jev | 11/11 | 11/11 in each |
| Distractors proposed | 0/4 | 0/4 in each |
| `kmp_write_memory` partner proposed | 2/2 | 2/2 in each |
| Partner questions per fact, 318-fact about | 25,077 tokens | 3,444–3,609 |
| Focused review per fact, 318 facts (partners and typing) | about 27k | 4,814 / 4,701 / 4,701 |
| A write on the 318-fact about | 26,432 | 4,794 in each |
| A write on the 33-fact about | 3,584 | 3,584 |
| Curation Jev tokens over the corpus | 311,027 | 225,059 |

The partner round meets the 3–4k estimate; the whole write stays near 4.8k
because typing the pairs adds about 1.4k. Every other floor of the corpus
holds in the three samples.

**Lifecycle proposal in the receipt (4e).** A new fact that names the same
principal anchor as a current fact of its about and has the same entry kind
is proposed as `supersedes`. Measured without Jev:

- On every fact of the judged corpora, taken as just written: 68 pairs, none
  of them a replacement or a state update a reader marked (0/68); one is a
  listed distractor (INC-4711 as a campaign code name). On a large about the
  rule pairs routine notes that share `p95`, `Q3` or `sa-east-1`.
- On FactConsolidation, written fact by fact with every proposal accepted:
  6k, 2 pairs (2 right) of the 161 the declared corpus holds; 32k, 16 pairs
  (11 right, 69%) of 837. Its facts carry almost no identifiers (6 of 455
  and 76 of 2,310 have a digit). The accepted pairs touch 1 of the 74
  `current_after_supersession` questions at 6k and none of the 63 at 32k,
  so R@1 on them would stay at 0.284 (at most 0.297) and 0.381, far from
  the 1.0 of the declared corpus.
- With Jev reading each pair first (duplicate, update_state, supersede,
  contradict, novel; about 470 tokens a pair): of the 4 pairs in the
  focused reviews it withdrew 3, including the listed distractor, and kept
  one wrong one (a deploy and an office move that share `2.4.1`, read as a
  state update), the same in the three samples. It withdrew the false
  `supersedes` the rule put in a real write's receipt.

Both modes stay off by default (`write-relations.json` `lifecycle`:
`rule` or `jev`). They met neither registered bar: the rule's precision is
0 on the judged corpora and its recall about 1% on FactConsolidation, and
the Jev reading kept a pair that shares an anchor without a relation.

A fourth recording measured Jev's real latency: a judged ask adds about
320 ms (narrow) and 400 ms (wide) on the trap asks and about 300 ms on the
retrieval cases, which the gate saves on every ask it settles; a focused
review of a fact on the 318-fact about takes about 535 ms of Jev (at most
572 ms), on the 33-fact one about 590 ms.

Recording the three samples cost 916,442 Jev input tokens ($0.038), and the
latency recording 448,759 more ($0.019).

**Partner cap of the review without `focus`.** Past the cap, the review
asks Jev for no orphan's partner in an about. Caps of 60, 120 and 240
were compared on payments (abouts under 60, the same request at every cap)
and on two deterministic subsets of the atlas case, 120 and 240 facts, that
keep every fact of its gold (3 recorded samples each, measured in replay; the
cap-60 arm read the verdict book of the same sample). The registered rule
kept 60; the maintainer then set the default to 120 (27 Sept 2026) and allowed 512
by configuration:

| | cap 60 | cap 120 | cap 240 |
|---|---|---|---|
| Gold missing found, atlas 120 / 240 | 3/3 / 3/3 | 3/3 / 3/3 | 3/3 / 3/3 |
| Proposed right, atlas 120 (s1/s2/s3) | 3/3 in each | 6/14, 6/14, 6/12 | as 120 |
| Pairs of two noise facts proposed, atlas 120 | 0 | 8, 8, 6 | as 120 |
| Jev tokens per review, atlas 120 | about 14.6k | about 54k | as 120 |
| Atlas 240 | no partner round | no partner round | refused by the provider |

At 120 the partner round found three true relations of the pricing chain
that the kernel never pairs (price rise, price list, churn, loyalty
discount), and proposed eight pairs of routine notes that share a template
(two people approving the same offsite's budget, read as a contradiction).
At 240 the partner request (about 104 KB) is refused with
`max_tokens_exceeded` in every sample, so the review falls back to kernel
pairs with a "Jev unavailable" warning. Recording cost about 306k Jev input
tokens ($0.013).

**Partner cap 512 by configuration (27 Sept 2026).** A store's
`curate.json` `{"partner_facts": 512}` raises the cap; past 255 facts the
round reads the about in windows of at most 240 options, one winner per
window, and a final choice between two or more winners. Every request now
carries at most 24k estimated tokens (1.5 bytes a token, the worst density of
108 recorded requests; median 2.65). Pre-registered in a note kept with the
private bench data (outside the repository),
recorded with the real Jev (3 samples, a fresh cassette and verdict book
each), measured in replay; the 60/120 figures are the ones above, and the
316-fact atlas case at 60/120 (no round) comes from the verdict book of the
512 recording. Path edges are relations of the gold paths the kernel never
pairs (5 possible). Payments and the 118-fact subset ask the same requests at
120 and 512.

| | 60 / 120 | 512 |
|---|---|---|
| Gold missing, atlas 238 / 316 | 3/3 / 3/3 | 3/3 / 3/3 in every sample |
| Path edges found, atlas 238 / 316 | 0 / 0 | 2 / 2 in every sample |
| Precision, atlas 238 | 0.50, 0.43, 0.50 | 0.36, 0.36, 0.33 |
| Precision, atlas 316 | 0.43 in each | 0.42, 0.36, 0.36 |
| Template pairs (noise–noise), atlas 238 / 316 | 3 / 4 | 9 / 7–9 |
| Jev tokens a review, atlas 238 | about 36k | about 130k (10 requests, 2.1–2.3 s) |
| Jev tokens a review, atlas 316 | about 48k | about 160k (12–13 requests, 2.6–3.2 s) |

At 512 the round finds the price rise → price list and loyalty discount →
churn relations in both abouts, and adds template pairs such as two people
changing the alert routing of the same service (typed `supersedes`, which a
reader may accept; the gold does not). Recording cost 871k Jev input tokens
($0.037) and the confirming filter 14k more ($0.0006).

Two cheap filters of the round's pairs were measured as variants
(`curate.json` `partner_filter`), with a registered bar (+0.15 precision and
at most half the template pairs on both atlas abouts, no gold pair lost, at
most one path edge lost, payments' precision kept):

| | atlas 238 precision | atlas 316 precision | path edges | payments gold |
|---|---|---|---|---|
| none | 0.33–0.36 | 0.36–0.42 | 2 / 2 | 8/8 |
| `rare_term` (the pair shares a term of at most 2 % of the about) | 0.50–0.57 | 0.50 | 1 / 1 | 6/8 |
| `confirm` (a yes/no per pair, through the book; about 2k tokens) | 0.39–0.42 | 0.42–0.50 | 2 / 2 | 8/8 |

`rare_term` drops two of payments' gold pairs that share no rare word and
one true path edge; `confirm` withdraws only two template pairs of seven to
nine. Neither met the bar; both stay off.

## First result (2026-09-25, `jev-1.13.0`, payments case only)

| Metric | Value |
|---|---|
| Missing relations found | 8/8 (1.00) |
| …typed as a reader accepts | 6/8 (0.75) |
| Distractors left untyped | 4/4 (1.00) |
| Planted bad declarations flagged | 4/5 (0.80) |
| Flags that were planted bad | 4/4 (1.00) |
| Sound declarations left alone | 4/4 (1.00) |
| Pre-write checks decided right | 5/5 (1.00) |
| Ask MRR, without → with re-ranking | 0.375 → 0.875 |
| Ask answer in top 5, without → with | 4/8 → 8/8 |
| Cost of the whole run | 8 requests, 16,257 input tokens |

What the misses say:

- **Direction is not audited.** The planted `supersedes` that runs from the
  old PDF-only rule to its April replacement was not flagged. The audit asks
  whether the why supports the type, and it does, but it never asks which
  way the relation runs. Asking the direction is the next improvement.
- **Replacement read as contradiction.** "Retries twice" against "from 2.5,
  retries once" was typed `contradicts`, not `supersedes`. The two readings
  are close, and the agent still decides.
- **A paraphrase typed `answers`.** The kernel could not pair it; Jev paired
  it correctly, then chose a weaker type.
- **Kernel versus Jev pairing.** Kernel signals found the status update, the
  causal decision and both equivalences. Jev's partner step found the
  replacement, the contradiction, the support and the paraphrase, which share
  no rare identifier.
- **Plain lexical Ask missed a Spanish question** whose answer repeats
  "10.000 euros". Re-ranking put it first.

## What this does not prove

- **The corpus is small.** One case and 33 facts. Every fact fits in the
  re-ranking pool, so re-ranking reads the whole store. On a real store with
  307 facts it gave no gain in four questions
  (`evidence-rerank.md`), because the answer never entered the pool. The
  large gain here is therefore the best case for re-ranking, not the
  typical one.
- **The same author** wrote the corpus and the prompts Jev is asked. A corpus
  written by someone else would test that bias.
- **One recording.** The cassette pins one set of answers. Jev is not
  guaranteed to give the same answers when recorded again, so a re-recording
  is a new measurement, not a check.
- **Thresholds.** The 0.3/0.7/0.5 thresholds were not tuned on this corpus.
  They were fixed before it existed.

Grow the corpus with new cases, especially large stores and relations whose
direction matters, before tuning anything on these numbers.

## On a real store

Measured on a copy of a working store (12 abouts, 410 events). The calls are
the ones Codex agents actually made there from 15 September 2026, replayed
against the plain copy and against one opted into Jev (`rerank.json`,
`wake-focus.json`, pool 400 × 300 chars). Only numbers are recorded here.

- **How agents use Wake.** Of 2,342 Wake calls, 2,007 were continuations:
  agents page until the packet is complete, as `READ_INCOMPLETE` asks. The
  load that matters is what it takes to finish, not the first page.
- **Focused Wake on 20 real intents.** Reading to completion took 6.1 MB
  plain and 3.9 MB focused (−36%). On the heaviest intents it went from
  981 KB to 371–461 KB (−53 to −62%), and from 113 pages to 44–54. The first
  page does not shrink: it is filled to its 10 KB budget either way. The
  proof paths, which the focus does not touch, now dominate what is left.
  Jev kept 16–194 of 642 evidence entries.
- **Proof paths focused too.** A focused Wake now keeps only the proof
  relations that touch a memory its kept evidence stands for. Over the same
  20 real intents, reading to completion dropped from 6.1 MB to 2.0 MB
  (−67%, against −36% with evidence alone). The heaviest intent went from
  981 KB and 113 pages to 56 KB and 7 pages. On the judged corpus every
  required memory is still delivered, and the focused first page fell to
  2.8–5.9 KB from 4.6–8.2 KB.
- **Order.** The projection used to page Wake evidence by its JSON content,
  which dropped the judged order. For an intent about issue #187, the first
  six evidence entries are now #187 decisions. Before, the first #187 fact
  came eleventh, after constraints sorted by name. The unfocused Wake keeps
  the projection's order: honoring its own prioritization scored 13/15
  against 14/15 on the corpus.
- **Ask.** 41 distinct real questions. The re-ranker had little to order:
  in 10 of 30 replayed asks nothing was admitted, and 8 were rejected as
  malformed in both copies. 47% of real asks were followed directly by
  another ask, so re-asking, not ranking, is where Ask loses the most.

