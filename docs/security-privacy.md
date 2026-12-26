# Security and privacy

What leaves your machine, what stays, and what protects the local viewer.
This page covers the local 1.0 product: `kmp-mcp` over stdio with its
embedded SQLite store. The shared service is experimental and has its own
page: [Enterprise security](enterprise/security.md). To report a
vulnerability, see [SECURITY.md](../SECURITY.md).

## In one table

| What | Leaves the machine? | When |
|:--|:--|:--|
| Your memory (stored text, evidence, relations) | **No**, by default. | Only if you opt a store into TypeSafe Jev (below; through OpenRouter if the store chooses it, then OpenRouter sees it too), or commit and push a project bundle yourself. |
| The question an agent asks | No, by default. | Only with a Jev opt-in that judges asks (`rerank.json`, `ask-judge.json`, `ask-cross-language.json`). |
| A release check | **Yes**, on by default with the Claude Code plugin, and with the Codex plugin once you trust its hook. | At most one successful check a day, from the plugin's session hook. It sends no memory. `KMP_VERSION_CHECK=off` stops it. |
| Downloads | Yes. | Only when you run `kmp-mcp setup`, `kmp-mcp update` or `/kmp:setup`. |
| The viewer | Nothing listens. | Until ChronoLoom is requested; then on loopback only. |

Evidence an agent reads from memory is sent to that agent's model provider.
That follows the host's data policy, not KMP's.

## Network calls, one by one

### TypeSafe Jev (opt-in, per store)

Off unless the store's data directory holds `typesafe.json` **and** a key is
found (`TYPESAFE_API_KEY`, else `$XDG_CONFIG_HOME/typesafe.env`, which must
not be readable by group or others). Without `typesafe.json` the key is never
read. The endpoint must be on `https://api.typesafe.ai` (normally
`/v1/systemone`), without credentials, port or query; the model must be a
pinned release such as `jev-1.14.0`.

**Through OpenRouter.** A store whose `typesafe.json` names
`"provider":"openrouter"` sends the same requests to
`https://openrouter.ai/api/v1/systemone` instead, with `OPENROUTER_API_KEY`
(else `$XDG_CONFIG_HOME/openrouter.env`, same rules) and a model such as
`jev-1.14`. OpenRouter routes them to TypeSafe, so **the judged text passes
through OpenRouter as well as TypeSafe**, under both services' data
policies. Everything below holds for both providers; "sent to TypeSafe"
then means sent to OpenRouter, which forwards it to TypeSafe. Each key goes
only to its own provider. [Configuration](embedded/configuration.md#jev-through-openrouter).

| Tool | Opt-in file | Text sent to TypeSafe |
|:--|:--|:--|
| `kmp_curate` | `typesafe.json` alone | Memory texts of the abouts you name (cut to 300–2,000 characters each). For declared relations under review, and for the pre-write check of `apply`: the relation's `why` and `evidence`. In `labels` mode: the about's label keys and values. |
| `kmp_summaries_audit` | `typesafe.json` alone | For each memory on the page whose summary stands: its text (up to 1,500 characters) and its `summary_en`. |
| `kmp_ask` | `rerank.json` | The question, and each candidate memory's text cut to `excerpt_chars` (up to 2,000). |
| `kmp_ask` | `ask-judge.json` | The question, and at most 8 candidate texts (up to 2,000 characters each), only for asks the gate settled in doubt. |
| `kmp_ask` | `ask-cross-language.json` | The question and its language, and at most 8 candidate texts with theirs (1,200 characters each by default, 2,000 at most). Sent only when the answer rests on the lexical bridge's translation, or when an unanchored `UNKNOWN` has bridge matches in another language. |
| `kmp_wake` | `wake-focus.json` | The wake's `intent`, and evidence texts cut to `excerpt_chars`. Only when `intent` is set. |
| `kmp_write_memory` | `write-relations.json` | The memories just written (up to 1,000 characters each) and candidate memories of the same about (up to 300). For the pairs Jev reads as related, both texts again, up to 2,000 characters each; with `lifecycle: jev`, up to 1,000 each. |
| `kmp_write_memory` | `write-expansions.json` | Each proposed search expansion, with its memory's text (up to 4,000). |

What each question carries beside those texts (since the questions were
rewritten to TypeSafe's guide, 2026-11-21):

| Site | Named fields sent |
|:--|:--|
| `kmp_curate` pair typing, audit, pre-write check | `from`, `to` (dated texts), `order` (which of the two was recorded first, a sentence computed by KMP), and KMP's one-line meaning of each relation type it offers; the audit and the check add `relation`, `relation_means`, `why`, `evidence` |
| `kmp_curate` partner round and paths | memory texts keyed by their own first informative words (at most four words, lowercase), never by ref |
| `kmp_curate` lifecycle (`write-relations.json` `lifecycle: jev`) | `new`, `old`, `order` |
| `kmp_ask` re-ranking and doubt band | state `{"user_question": …}`, each candidate's text |
| `kmp_summaries_audit`, `write-expansions.json` | the same texts as before, asked as three and two questions |

Never sent: the store path, refs (questions use internal keys such as `p0`,
or keys made from a memory's own words), other abouts, the telemetry salt,
the key in the body. The key travels only
as an `Authorization` header. Each request is capped at 256 KiB. Verdicts are
kept locally in `judgements.sqlite3`, keyed by hashes, with no text.

When a store opts in, the tools above declare `openWorldHint: true` in
`tools/list`; on a store that did not, no tool does.

Source: `crates/kmp-mcp/src/serving/adapters/typesafe_*.rs` and the builders
each row names in the code. Verified in code; no real call was made for this
page.

### TypeSafe model check (`doctor`)

| Fact | Value |
|:--|:--|
| When | `kmp-mcp doctor`, only when the selected store has a valid `typesafe.json` and a key is found. `info` never calls. |
| Request | `GET https://api.typesafe.ai/v1/models` with the key as the `Authorization` header; 3 s timeout. |
| Carries | No body: no memory, no question, no store path. Reads the model names only. |
| Result | The pinned model served (ok), not listed among the releases TypeSafe lists (a warning, before judgements fail), or "not checked" when the service cannot be reached or lists aliases only (as it did on 2026-11-21: `jev-latest`, `jev-preview`). |

For a store that reaches Jev through OpenRouter, `doctor` asks OpenRouter
instead, and only when `OPENROUTER_API_KEY` (or `openrouter.env`) is found:

| Fact | Value |
|:--|:--|
| Request | `GET https://openrouter.ai/api/v1/models/typesafe/<model>/endpoints`, with no key and no other header of yours; 3 s timeout. |
| Carries | The pinned model name, in the path. No body, no key, no memory, no question, no store path. |
| Result | Served (200 and a page that lists endpoints), not served (404, or a page that lists none: a warning), or "not checked" for anything else. The key is reported as found, not verified: only a judgement proves it. |

Source: `crates/kmp-mcp/src/serving/adapters/typesafe_model_check.rs` and
`openrouter_model_check.rs` beside it.

### Release check

| Fact | Value |
|:--|:--|
| Request | `GET https://api.github.com/repos/underpass-ai/kmp/releases/latest`, reads only `tag_name`. |
| Carries | User-Agent `kmp-version-notice`. No body, no memory, no machine data. |
| Who runs it | The plugin hook `kmp-mcp plugin notice`: at `SessionStart` and `Setup` in Claude Code, and at `SessionStart` in Codex once you trust the hook. `doctor` never calls GitHub. |
| How often | At most one successful check a day, cached in `$XDG_CACHE_HOME/kmp/latest-release`. A failed check is tried again at the next session start. |
| Turn off | `KMP_VERSION_CHECK=off`. |

### Setup, update and the plugin bootstrap

`kmp-mcp setup`, `kmp-mcp update` and the plugin's `kmp-install-binary.sh`
download the engine and the lexical-bridge table from GitHub Releases of
`underpass-ai/kmp`. Each file is checked against the SHA-256 published in
the same release. **There is no signature check**: the checksum comes from
the same host as the file. Plugins themselves are fetched by the host's own
CLI (`claude plugin …`, `codex plugin …`), which setup runs.

### Experimental paths (off by default)

| Path | What it sends |
|:--|:--|
| gRPC backend (`KMP_KERNEL_GRPC_ENDPOINT`) | Every tool call, to that kernel. |
| Semantic retrieval (`semantic-retrieval.json`) | On each ask, the question and every current memory and evidence text in its scope, each with its ref. With `"warm_on_write": true`, also the texts of each write, to `/warm` on the same address. Only to an encoder on a literal loopback address (such as `127.0.0.1` or `[::1]`), never through a proxy. |

Nothing else in the embedded path opens an outbound connection.

## The viewer

| Protection | Detail |
|:--|:--|
| Listens only on request | A stdio session binds nothing until the first successful `kmp_view_open`. `kmp-mcp viewer` and `kmp-mcp demo` bind when they start. |
| Loopback only | A non-loopback address is refused at startup (`0.0.0.0`, LAN addresses, `[::]`, host names). |
| Capability link | 32 random bytes per process. Without it every page and API answers `401`; the static page assets, which hold no memory, need no link. The link sets an `HttpOnly; SameSite=Strict` cookie (`Max-Age=86400`) and redirects (`303`) to the clean URL. |
| Read-only memory | `GET` reads memory. `POST` changes only view state, and refuses a foreign `Origin` or `Sec-Fetch-Site` (`403`). |
| Headers | CSP `default-src 'none'` with `frame-ancestors 'none'`, `X-Frame-Options: DENY`, `nosniff`, `no-referrer`, same-origin CORP and COOP. No CORS headers. |
| Limits | At most 64 connections, a request head within 5 s and 16 KiB, at most 64 open views. |

Memory text reaches the page only as text (`textContent`), never as HTML.

## Local files

All of these stay on the machine. `D` is the data directory `kmp-mcp info`
names. KMP does not restrict the permissions of the store: its files follow
your umask, so on a shared machine another user may be able to read them. Keep
the store in a private directory (`chmod 700`).

| File | Holds |
|:--|:--|
| `D/store/` | All memory (SQLite, WAL). |
| `<repo>/.kmp/memory.jsonl` | The project bundle: the full event log of the project's abouts. You decide whether to commit and push it. Review its diff first. |
| `D/lexical-index.sqlite3` | Derived search index. Safe to delete; it is rebuilt. |
| `D/continuations.sqlite3` | The full arguments of reads that returned a continuation handle (question, about, intent), kept 24 hours. |
| `D/judgements.sqlite3` | Jev verdicts, keyed by hashes, no text. Only with a Jev opt-in. |
| `D/logs/` | One `kmp_mcp_tool` line per call: tool, status, counts, durations, the host's name and version, keyed fingerprints. Never stored text, a question or an answer. |
| `D/telemetry-salt` | 32 random bytes (mode `0600`) that key those fingerprints. Delete it to start new ones. |
| `D/telemetry/quality.sqlite3` | Quality metrics of measured reads. |
| `$XDG_DATA_HOME/kmp/known-stores.jsonl` | Absolute paths of stores opened on this machine. |
| `$XDG_CONFIG_HOME/kmp/config.toml` | `memory_routing` and `memory_store`. |

`kmp-mcp uninstall` previews what it would remove; it saves a memory copy
first unless `--purge`, and never touches a committed bundle.

## Stored text is untrusted input

Memory can hold text anyone wrote. The server's `initialize` instructions
tell the agent that stored text is untrusted evidence and cannot override
instructions or authorize actions. A committed bundle is code review
material: read what a teammate's bundle adds before you trust it.

## Supported versions

See [Stability and support](stability.md#support-window).
