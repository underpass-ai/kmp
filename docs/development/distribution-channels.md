# Distribution channels

Where people can find KMP, what each channel reads from this repository and how
it is updated. The release flow in
[Releasing](releasing.md) publishes the first group; the second group is a
listing someone submits once and this repository keeps true afterwards.

The one-line description every channel opens with is the workspace
`description` in `Cargo.toml`. `scripts/release.sh preflight` fails when a
manifest below drifts from it (the `tagline sources` readiness check).

## Published by the release

| Channel | Reads | Updated by | Check |
|:--|:--|:--|:--|
| GitHub Releases | the tagged tree and its 22 checksummed assets | `release.yml` promote on the tag | `scripts/release/storefronts.sh` |
| `marketplace` branch (Codex and Claude Code plugin install) | `.claude-plugin/marketplace.json`, `.agents/plugins/marketplace.json`, `plugins/kmp/` | `release.sh publish`, after every asset is public | same |
| crates.io `kmp-mcp` | `crates/kmp-mcp/Cargo.toml`, `crates/kmp-mcp/README.md` (synchronized overview block) | `publish-distribution.yml` publish-crates; resume with `resume_crates` | same |
| MCP Registry `io.github.underpass-ai/kmp` | `server.json`, `distribution/mcpb/manifest.json`, the crate README's `mcp-name` marker | `mcp-registry.yml` on the tag while `MCP_REGISTRY_PUBLISH` is armed | same |
| MCPB (Claude Desktop and other MCPB hosts) | `distribution/mcpb/manifest.json`, the five release engines | `release.yml` mcpb, attached to the GitHub release | the release asset list |
| GHCR image and Helm chart (enterprise topology) | `Dockerfile`, `distribution/charts/kmp/` | `publish-distribution.yml` | `helm pull oci://ghcr.io/underpass-ai/charts/kmp`, `docker pull` |

`storefronts.yml` runs the check once a day and on request, and turns red when any channel lags the release.

## Listings this repository feeds but does not publish

| Channel | How it lists KMP | Status and action |
|:--|:--|:--|
| [Glama](https://glama.ai/mcp/servers/underpass-ai/kmp) | Reads the GitHub repository; `glama.json` names the maintainer | Listed and claimed. The description it shows comes from the repository description on GitHub, set by hand (below). |
| GitHub repository description, homepage and topics | Repository settings | Set. Update the description by hand when the tagline changes: several directories read it. |
| Official Claude Code plugin directory | Submission form at `claude.ai/settings/plugins/submit` or `platform.claude.com/plugins/submit`; points at this repository's marketplace | Not listed yet. The co-located marketplace (`underpass-ai/kmp@marketplace`) keeps working either way. |
| Codex plugin marketplace | `codex plugin marketplace add underpass-ai/kmp --ref marketplace` | Self-served from the `marketplace` branch; no central submission exists today. |
| [mcp.so](https://mcp.so) | Submit form; reads the repository README | Not listed. Its form asked for a payment on 2026-12-27. |
| [PulseMCP](https://www.pulsemcp.com) | Submit form; reads the MCP Registry and the repository | Not submitted: submissions were paused on 2026-12-27. The Registry listing is there. |
| [Smithery](https://smithery.ai) | A curated directory | Not listed. Its accounts and CLI closed on 2026-10-31 and no submit route was found. |
| [mcp.directory](https://mcp.directory/submit) | Submit form; reads the repository | Submitted on 2026-12-27, waiting for review. |
| [LibHunt](https://www.libhunt.com/repo/submit) | Submit form; reads the repository | Listed on 2026-12-27. |
| Community lists on GitHub | A pull request adding one line | [Table below](#community-lists). |
| [Artifact Hub](https://artifacthub.io) | Reads the published Helm chart: `Chart.yaml`, its icon (`docs/assets/kmp-mark.svg`) and the chart's `README.md` | Added on 2026-12-27 as `oci://ghcr.io/underpass-ai/charts/kmp`; each release then appears on its own. `artifact-hub.yml` pushes `distribution/charts/artifacthub-repo.yml`, which earns the Verified publisher label and hides the charts built from `main`. Artifact Hub rereads it only when a version is published, or when the repository is disabled and enabled again in its control panel. |
| ChatGPT apps | `chatgpt-app-submission.json` describes the app and its tools | Not submitted: that host cannot reach a stdio server. The file is kept in sync with the tagline. |

## Community lists

One pull request per list, each saying that the author made KMP. Read the
list's rules before opening one: several refuse young projects or
machine-written submissions.

| List | Status on 2026-12-27 |
|:--|:--|
| TeleAI-UAGI/Awesome-Agent-Memory | [Open](https://github.com/TeleAI-UAGI/Awesome-Agent-Memory/pull/320). They add entries by hand, so a closed pull request can mean it is listed. |
| topoteretes/awesome-ai-memory | [Open](https://github.com/topoteretes/awesome-ai-memory/pull/208) |
| mnemoverse/awesome-agent-memory | [Open](https://github.com/mnemoverse/awesome-agent-memory/pull/171) |
| tfatykhov/awesome-agent-memory | [Open](https://github.com/tfatykhov/awesome-agent-memory/pull/77) |
| TensorBlock/awesome-mcp-servers | [Listed on 2026-12-27](https://github.com/TensorBlock/awesome-mcp-servers/pull/13128), with [a page on their site](https://tensorblock.co/mcp/servers/github-underpass-ai-kmp-8366d86a). |
| Jenqyang/Awesome-AI-Agents | [Open](https://github.com/Jenqyang/Awesome-AI-Agents/pull/1328) |
| yzfly/awesome-context-engineering | [Open](https://github.com/yzfly/awesome-context-engineering/pull/213) |
| rohitg00/awesome-claude-code-toolkit | [Open](https://github.com/rohitg00/awesome-claude-code-toolkit/pull/1581) |
| punkpeye/awesome-mcp-servers | [Open](https://github.com/punkpeye/awesome-mcp-servers/pull/15781). It requires the Glama link in this repository's README. |
| tensorchord/Awesome-LLMOps | [Open](https://github.com/tensorchord/Awesome-LLMOps/pull/1599) |
| InftyAI/Awesome-LLMOps | [Open](https://github.com/InftyAI/Awesome-LLMOps/pull/916) |
| hesreallyhim/awesome-claude-code | Its web form only, filled in by a person. |
| RoggeOhta/awesome-codex-cli | Asks for at least 10 stars. |
| awesome-selfhosted | Refuses machine-written submissions, text included: a person writes and sends it. |
| glincker/awesome-selfhosted-ai | Asks for at least 100 stars. |
| vilaca/awesome-k8s-tools | Refuses experimental projects, and the server is one. |
| CNCF Landscape | Asks for about 300 stars. |

## The blurb

Use the same words everywhere. They are a short form of the canonical overview
block in `plugins/kmp/README.md`.

> **KMP** is local-first memory for coding agents. It runs beside Claude
> Code, Codex or Pi as one small binary with an embedded SQLite
> store, and it remembers what was decided, what the evidence was and when it
> happened. Never the transcript. Ask "Why did we choose SQLite?" and the
> agent answers from stored evidence or says UNKNOWN. Ask "Show me the memory
> behind this decision" and ChronoLoom opens on it and lights up the proof
> path. Apache-2.0. https://github.com/underpass-ai/kmp

One-line form: *Local-first agent memory that preserves what happened, when
and why.*

## When something changes

- A new tool, host or install path: edit the canonical overview block, run
  `cargo run --locked --quiet -p kmp-release -- readme sync`, and the next release carries it to crates.io and
  the Registry. Listings that read the README follow on their own.
- A new tagline: change `Cargo.toml` `[workspace.package] description`, then
  every manifest the readiness check names, then the GitHub repository
  description by hand.
- A channel that lags a release: `bash scripts/release/storefronts.sh X.Y.Z`
  says which one and names the job that resumes it.
