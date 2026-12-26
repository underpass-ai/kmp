# LongMemEval and LoCoMo with your own model

`scripts/performance/memory_exam` repeats KMP's end-to-end scores on a machine
you control: KMP finds, a model answers, a model judges.

```text
 SEARCH ───► ANSWER ───► JUDGE ───► SCORE
  KMP        your        your       right
  no model   model       model      of all
```

The [memory bench](memory-bench.md) measures KMP without a reader and decides
changes. This one gives the figure memory systems publish.

## What you need

- A `kmp-mcp` binary: `cargo build --release --locked -p kmp-mcp`.
- `uv`, or Python 3.12 with `tiktoken==0.14.0`. Only the search counts tokens.
- One or two models behind a server with the OpenAI chat protocol (vLLM,
  llama.cpp, SGLang, Ollama) that accept about 24,000 tokens: 7,000 of memories
  and up to 12,000 of reasoning and answer.
- About 300 MB for LongMemEval-S.

No key and no paid service is involved unless you point it at one.

## Run it

From the repository root, with two servers already listening:

```sh
E='uv run --no-project --with tiktoken==0.14.0 python -m scripts.performance.memory_exam'

$E run --exam longmemeval --out ~/memory-exam \
  --reader qwen4-35b-a3b        --reader-url http://127.0.0.1:8000/v1 \
  --judge muse-glimmer-1.5-30b  --judge-url  http://127.0.0.1:8002/v1

$E run --exam locomo --out ~/memory-exam \
  --reader qwen4-35b-a3b        --reader-url http://127.0.0.1:8000/v1 \
  --judge muse-glimmer-1.5-30b  --judge-url  http://127.0.0.1:8002/v1
```

`run` downloads the questions and prompts, then does the four steps. Each step
also runs alone (`fetch`, `search`, `answer`, `judge`, `score`), and rows are
kept as they arrive: the same command goes on where a stopped run was. The
result is `~/memory-exam/<exam>/score.<reader>.<judge>.<rubric>.md`.

| Option | For |
|---|---|
| `--limit 3` | a first try on three stores; use another `--out`, or the full run continues from it |
| `--reader-url A,B` | several copies of one model, asked in turn |
| `--reader-key-env NAME` | a server that wants a key: the variable that holds it, never the key |
| `--reader-extra '{"reasoning_effort":"high"}'` | JSON added to every request |
| `--scratch /dev/shm` | the disposable stores on a memory disk |
| `--no-ceiling` | skip the second arm and halve the reading |

The commands above search without the optional encoder. The scores below were
measured with it: see [Repeat the published scores](#repeat-the-published-scores).

## What is measured, exactly

| | LongMemEval-S | LoCoMo |
|---|---|---|
| Questions | all 500, 30 of them unanswerable | the 1,540 of categories 1-4; category 5 is left out, as in the published scores |
| Stores | one per question, about 500 turns | one per conversation, about 600 turns |
| What KMP is given | raw turns, their order and time | the same, with the caption of a shared image |
| What the reader gets | up to 7,000 tokens of what KMP returned | the same |
| Reader's prompt | LongMemEval's own | Mem0's `memory-benchmarks` |
| Judge's prompt | LongMemEval's own (`official`) | Mem0's (`mem0`), and LongMemEval's (`strict`) |

- No model writes a memory: KMP stores the turns as they are.
- The store never holds the answer, and the names that give it away
  (`answer_…` sessions, `…_abs` questions) are masked first.
- The prompts are downloaded at a fixed commit and refused if a byte differs.
- Every call is a new conversation at temperature 0. The judge is not told
  which arm wrote an answer.
- `evidence` is the ceiling: the same reader with only the passages the
  benchmark marks as the answer. It separates what the search missed from what
  the reader got wrong. It can score below `kmp`.
- LoCoMo publishes no judge. Mem0's accepts one right item of a list and dates
  14 days off, so read it only beside scores that use it, and read `strict` for
  whether the answer was whole.

Scores compare only with the same reader, the same judge and a similar number
of tokens. Say all three when you quote one.

## Measured on 2026-12-26

Both models ran locally, on two RTX 3090 cards each. Qwen4-35B-A3B answered and
Muse-Glimmer 1.5 30B judged, both in 8 bits on vLLM with no `--reader-extra` or
`--judge-extra`. KMP searched with the optional local encoder.

| Exam | Judge's prompt | KMP | 95% interval | Ceiling | Tokens a question |
|---|---|---|---|---|---|
| LongMemEval-S | `official` | **92.6** (463/500) | 90.4-94.8 | 94.0 | 6,982 |
| LoCoMo | `mem0`, lenient | **94.9** (1,461/1,540) | 93.7-96.0 | 96.3 | 6,979 |
| LoCoMo | `strict` | **87.3** (1,344/1,540) | 85.6-88.9 | 89.1 | 6,979 |

- Quote the two LoCoMo scores together: they are the same answers.
- KMP found all the marked evidence for 466 of 470 LongMemEval questions and
  1,381 of 1,536 LoCoMo questions. Without the encoder LoCoMo falls to 80.8%.
- Weakest: LoCoMo's inferences (`open_domain`, 78.1 and 68.8), its lists
  (`multi_hop`, 74.5 when strict) and LongMemEval's unanswerable questions
  (22 of 30).
- With the two models swapped, Muse-Glimmer answering and Qwen4 judging,
  LongMemEval-S gives 92.6 again (463/500, 90.2-94.8). No ceiling was measured
  that way round.
- GPT-6.2 Sol, given the same LongMemEval answers, scored KMP 93.8 and agreed
  with Muse on 488 of 500.
- KMP's ranking was tuned while measuring on these two benchmarks, so neither
  is an unseen test for it.

## Repeat the published scores

Everything the table was measured with, so that a second run can be the same
run.

| Part | Exactly |
|---|---|
| Reader | [`Qwen/Qwen4-35B-A3B-FP8`](https://huggingface.co/Qwen/Qwen4-35B-A3B-FP8) at `96ea0a8503cae69ab63ba4710bce595e50d2998e` |
| Judge | [`meta-models/Muse-Glimmer-1.5-30B`](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B) at `4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa`, reduced to 8 bits when loaded |
| Encoder | [`Qwen/Qwen3-Embedding-0.6B`](https://huggingface.co/Qwen/Qwen3-Embedding-0.6B) at `97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3` |
| Server | `vllm/vllm-openai@sha256:63a160daa7b2c7eac713d2097c6d84d52d4ccf9a935788acdd610a563d39d286` |
| Encoder's Python | 3.12, `torch==2.13.0`, `transformers==5.12.1`, `numpy==2.3.5` |

**1. The weights**, about 121 GB:

```sh
MODELS=$HOME/models
hf() { uvx --from huggingface_hub hf download "$1" --revision "$2" --local-dir "$MODELS/${1#*/}"; }
hf Qwen/Qwen4-35B-A3B-FP8            96ea0a8503cae69ab63ba4710bce595e50d2998e
hf meta-models/Muse-Glimmer-1.5-30B  4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa
hf Qwen/Qwen3-Embedding-0.6B         97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3
```

**2. The two models**, each on two 24 GB cards:

```sh
IMAGE=vllm/vllm-openai@sha256:63a160daa7b2c7eac713d2097c6d84d52d4ccf9a935788acdd610a563d39d286

docker run -d --gpus '"device=0,1"' --ipc=host -p 127.0.0.1:8000:8000 -v "$MODELS:/models:ro" $IMAGE \
  /models/Qwen4-35B-A3B-FP8 --served-model-name qwen4-35b-a3b \
  --pipeline-parallel-size 2 --max-model-len 32768 --max-num-seqs 10 --trust-remote-code \
  --gpu-memory-utilization 0.95 --language-model-only --reasoning-parser qwen4 \
  --enable-prefix-caching

docker run -d --gpus '"device=2,3"' --ipc=host -p 127.0.0.1:8002:8000 -v "$MODELS:/models:ro" $IMAGE \
  /models/Muse-Glimmer-1.5-30B --served-model-name muse-glimmer-1.5-30b \
  --quantization fp8 --tensor-parallel-size 2 --disable-custom-all-reduce --max-model-len 32768 --max-num-seqs 48 \
  --gpu-memory-utilization 0.95 --language-model-only --reasoning-parser muse_glimmer \
  --enable-prefix-caching
```

**3. The encoder**, left running in another terminal, from the repository root:

```sh
uv run --no-project --python 3.12 --with torch==2.13.0 --with transformers==5.12.1 --with numpy==2.3.5 \
  python scripts/semantic/server.py --port 8001 --max-tokens 512 \
  --model "$MODELS/Qwen3-Embedding-0.6B" --cache /tmp/memory-exam-vectors.sqlite \
  --model-revision Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3/first-512
```

**4. The exam**: the commands of [Run it](#run-it), each with these two options
added:

```sh
  --semantic-endpoint http://127.0.0.1:8001/rank \
  --semantic-revision Qwen/Qwen3-Embedding-0.6B@97b0c614be4d77ee51c0cef4e5f07c00f9eb65b3/first-512
```

Expect the search to bring the same memories, and the scores to land inside the
intervals above, not on the same figure: a model served to several questions at
once does not write the same words twice, even at temperature 0.

With this hardware the search took minutes, Qwen4 about half an hour for
LongMemEval and an hour and a quarter for LoCoMo, and Muse half an hour and two
hours to judge them. A run that stops goes on with the same command.

## Licence of the questions

LoCoMo is CC BY-NC 4.0: evaluation only. `--out` must be outside this
repository, and its questions, answers and stores stay there.
