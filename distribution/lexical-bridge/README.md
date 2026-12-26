# The shipped lexical-bridge table

`kmp-lexical-bridge.kmpb` is the table every release publishes as an asset and
`kmp-mcp setup` installs, once for the machine, at
`<user data home>/kmp/lexical-bridge.kmpb`. The server image carries the same
file at `/usr/share/kmp/lexical-bridge.kmpb`. It is what lets `kmp_ask` answer a
question written in one language from a memory written in another, with the
word pairs it used declared on every citation. The mechanism is documented in
[`scripts/lexical-bridge/`](../../scripts/lexical-bridge/README.md); this
file records what these exact bytes are made of, under what licence they
travel, and what was measured on them.

The release candidate copies this file and its checksum byte for byte
(`kmp-release candidate assemble --lexical-bridge distribution/lexical-bridge`),
and the directory is a release input: a rebuilt table is a candidate that no
longer matches until it is rebuilt too. `crates/kmp-mcp/tests/shipped_lexical_bridge.rs`
proves on every run that the kernel reads these bytes, that the checksum is
theirs, and that the documented pairs bridge.

## Provenance

| input | source | revision | licence |
|---|---|---|---|
| vectors | [`sentence-transformers/static-similarity-mrl-multilingual-v1`](https://huggingface.co/sentence-transformers/static-similarity-mrl-multilingual-v1), first 64 Matryoshka dimensions, one unit vector per word quantized to signed bytes | `b68f4122911bcffcd6e1f695f2d99cd6788972d8` | Apache-2.0 |
| word list | every whole Latin-script word in that model's `bert-base-multilingual-uncased` tokenizer vocabulary, joined with every whole Latin-script word in the [`sentence-transformers/LaBSE`](https://huggingface.co/sentence-transformers/LaBSE) tokenizer vocabulary | teacher as above; LaBSE `836121a0533e5664b21c7aacc5d22951f2b8b25b` | Apache-2.0 (both, Google) |

Built on 2026-09-05 with
`scripts/lexical-bridge/build.py --shipped-vocabulary --dims 64`:
177,388 words × 64 dimensions, 13.3 MB, `sha256` in
[`kmp-lexical-bridge.kmpb.sha256`](kmp-lexical-bridge.kmpb.sha256). The
header's provenance field names the teacher model.

No other source enters this table. The teacher's model card lists training
sets under other terms (MUSE under CC BY-NC 4.0, StackExchange duplicates
under CC BY-SA, OpenSubtitles); this artifact relies on the licence the
weights are published under, as every downstream use of a released model
does, and records that reliance here rather than leaving it implied. The
licence of this artifact is therefore the product's own, Apache-2.0, with
attribution to the two model releases above; `THIRD_PARTY_NOTICES.md` carries
the same line.

## Licence policy

Decided by the maintainers on 2026-09-05, once the chain above had been
checked at every source, and recorded here because this is where the
artifact's licence lives:

- **The vectors' licence is the teacher's declared Apache-2.0.** Its training
  sets under other terms do not reach the table. Relying on the licence a
  released model is published under is accepted, and stated rather than
  implied.
- **A word list may enter the shipped table under a permissive licence**
  (Apache-2.0, MIT, BSD, CC0) **or an attribution-only licence** (CC BY 3.0
  or 4.0). Attribution travels beside the asset — this file,
  `THIRD_PARTY_NOTICES.md`, the release notes — because the `.kmpb` format
  has one provenance field and it names the model. A table that carries a
  CC BY source is still distributed as a whole under Apache-2.0; the
  attribution obligation is met beside it, not inside it.
- **Share-alike and non-commercial sources do not enter**: CC BY-SA
  (`wordfreq`, FrequencyWords, Wiktionary) would carry into the artifact,
  and CC BY-NC (MUSE) would forbid the product's use. MUSE stays an
  evaluation set and nothing from it seeds the list. Copyleft on data (GPL,
  LGPL) does not enter either. MPL's file-level terms (RLA-ES) would be
  acceptable only with the derived list published under MPL beside the
  release, and are not needed while an attribution-only source carries the
  same forms.
- **Whatever enters, the numbers are re-measured on the table that ships**
  and recorded in this file before anything is claimed about it, and
  `THIRD_PARTY_NOTICES.md` names every source the table was built from.

The first source this policy admits beyond the two vocabularies above is
Google Books Ngrams (CC BY 3.0), Spanish and English 1-grams, for the
inflected forms this table lacks. A table built from it replaces this one
only with its provenance, its attribution and its numbers recorded here.

## Measured

Vectors, on the MUSE Spanish–English test dictionary (2,416 pairs, CC BY-NC
4.0, used to measure and never as a source). Of those pairs, 1,681 (70 %)
have both words in this table; the rest name a form the two vocabularies do
not carry, mostly inflected verbs. True pairs at or above the bar, over the
pairs the table holds / over every pair counting an absent word as a miss /
random Spanish–English pairs at or above it:

| bar | true, in table | true, all pairs | random |
|---|---|---|---|
| 0.40 | 0.90 | 0.63 | 0.003 |
| 0.45 (the kernel's) | 0.87 | 0.61 | 0.001 |
| 0.50 | 0.85 | 0.59 | 0.001 |

The in-table rate is the prototype's (0.87 at 0.45): same teacher, same
arithmetic. What this table lacks against the 86k-word prototype is
coverage, and coverage is exactly what the licence decision bought — the
prototype's list came from `wordfreq` (CC BY-SA) and could not ship.

Retrieval, on the judged collection (`scripts/ci/retrieval-baseline.sh` with
`KMP_LEXICAL_BRIDGE` pointed at this table instead of the 157-word fixture):
35 cases, `recall_at_1` 0.8714, `recall_at_5` 0.9714, `mean_reciprocal_rank`
0.9357, `ndcg_at_10` 0.9446, `answer_core_precision` 0.9143 — every recorded
floor held, and no case lost rank against the fixture run. Of the 694 word
types the judged cases use, 570 (82 %) are in this table.

That run held the floors and not the false-answer ceilings, and until
2026-11-21 nothing checked those with this table. They did not hold: the
vectors also put neighbours of one language together (`deadline≈final`,
`prefix≈prefer`, `deploy≈job`), and the anchored gate counted such a pair as
stating what a question asked. With this table one judged `singular_anchored_twin`
negative was answered at `high`, 13 of 360 synthetic "attribute not stored"
questions were answered at `high`, and 2 of 64 negatives of the frozen real
store were answered. The kernel now credits a pair only across two languages
and never for a function word (see [languages](../../docs/embedded/languages.md)),
and `scripts/ci/retrieval-baseline.sh` scores the judged collection and the
stress cases in `crates/kmp-mcp/tests/fixtures/lexical_bridge_stress/` with
these bytes, each against its own recorded rows
(`docs/development/retrieval-baseline-shipped-bridge.tsv`,
`docs/development/retrieval-bridge-stress-baseline.tsv`);
`crates/kmp-mcp/tests/shipped_lexical_bridge.rs` asks the stress negatives with
them on every test run.

What is not in it, by name, so nobody is surprised: inflected verb forms
(`congelaron`, `adelantó`, `froze`), some plurals (`auditores`, `auditors`)
and some domain nouns (`despliegue`, `canteen`, `backlog`). A question that
hinges on one of those matches within one language for that word. Closing
that gap takes a second source, and every source checked that carries
inflected forms comes under a licence other than the product's own — Google
Books Ngrams under CC BY 3.0, RLA-ES under MPL 1.1+. The licence policy
above says which may enter; this table predates that decision and carries
Apache-2.0 alone.

## Rebuilding

```bash
uv venv .venv && uv pip install --python .venv/bin/python tokenizers safetensors huggingface_hub numpy
.venv/bin/python scripts/lexical-bridge/build.py --shipped-vocabulary \
  --output distribution/lexical-bridge/kmp-lexical-bridge.kmpb
(cd distribution/lexical-bridge && sha256sum kmp-lexical-bridge.kmpb > kmp-lexical-bridge.kmpb.sha256)
```

Both revisions are pinned in `build.py`, so a rebuild from the same inputs is
the same bytes. Re-measure and update this file before claiming anything
about a table built from different ones.
