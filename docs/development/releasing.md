# Releasing

KMP uses semantic versions. A `vX.Y.Z` tag triggers the release and publishing
workflows; released tags and registry artifacts are immutable.

The `kmp-release` binary resolves the workspace from its current directory,
walking up to the nearest directory containing `Cargo.toml` and
`crates/kmp-release/Cargo.toml`. Reusing a binary or Cargo target directory
between checkouts does not select the checkout where it was compiled. Outside
a KMP workspace, supply `--root` where supported or all required file paths
for `readme` and `changelog`. The `scripts/release.sh` wrapper selects the
checkout containing that script before invoking the binary.

The candidate digest covers production source, build inputs and packaged assets.
Cargo integration tests under `crates/*/tests/` are separate executables and do
not invalidate a candidate when their contents change. They still run through
their normal checks. Keep production inputs out of those test directories;
`src/`, manifests, build scripts and crate assets remain bound to the candidate.

Release jobs restore Cargo caches before their first Cargo command. Platform
builds have distinct target keys; MCPB assembly and promotion also cache the
release tool. A cache hit depends on GitHub's branch visibility and retained
entries, so the first run can still compile. Cargo validates cached inputs and
the tag still promotes the exact verified candidate bytes.

## Two commands and a gate

A release is one editorial act and two words. Write the `[Unreleased]` notes
and commit them on a version branch, then run:

```bash
bash scripts/release.sh prepare X.Y.Z
```

That chains every mechanical step: `version`, commit `chore: prepare vX.Y.Z`,
push, `candidate` (dispatch, watch, verify, stamp), commit
`chore(release): seal X.Y.Z MCPB`, push, and open the pull request with
auto-merge armed. It refuses to run on `main`, does not bump a version whose
sources already read `X.Y.Z`, and skips a commit that already landed — so a
rerun after a failed step resumes rather than repeats. Pass an existing
workflow run ID as an optional second argument to reuse a build that was
already dispatched, exactly as `candidate` does.

Then merge — that is the full gate's decision, not this script's — update local
`main`, and say the last word:

```bash
bash scripts/release.sh publish X.Y.Z
```

That tags the reviewed candidate, waits until the GitHub release and all twenty-two
of its checksummed assets are public, and only then advances the protected
`marketplace` branch to that exact commit. It does not re-tag a version already
tagged, so a publication interrupted at the branch advance can finish.

Three decisions stay deliberate: writing the notes, merging the pull request,
and invoking `publish`. Everything below documents the individual verbs those
two compose, which remain available and unchanged.

## Preflight

Every gate in the release path fails closed, which is right, but each one runs
only at the step that needs it — so a tree with two problems reports them one
release attempt at a time, and a release attempt costs a fifteen-minute
candidate build. Preflight answers everything knowable from the tree at once,
without building anything:

```bash
bash scripts/release.sh preflight X.Y.Z
```

It checks the changelog section, that every version source listed below reads
`X.Y.Z`, that both marketplace catalogs describe the reviewed tree, that the
working tree is clean and the branch is pushed, and that the vendored contract
and publish chain gates pass. It reports every failure instead of the first, and
prints the candidate input digest a candidate has to be bound to.

`candidate` and `release` run it before doing anything expensive, so a build
cannot start against a tree that could never be tagged.

## Version sources

Keep these in lockstep with the release script:

- workspace and internal crate dependency versions in `Cargo.toml`;
- a non-empty version section promoted from `[Unreleased]` in `CHANGELOG.md`;
- the marketplace's marked public overview synchronized into the GitHub and
  crates.io READMEs;
- Helm `version` and `appVersion`;
- Codex and Claude plugin manifests;
- `server.json` and the MCPB manifest;
- `kernel_version` in `plugins/kmp/guide/memory.jsonl`: `version` rebuilds the
  engine and regenerates the guide assets;
- the `ref` in `.claude-plugin/marketplace.json`, which pins the immutable tag
  Claude Code clones.

```bash
bash scripts/release.sh version X.Y.Z
```

The script first turns the reviewed `[Unreleased]` entries into a dated
`[X.Y.Z]` section and refuses to bump anything when those notes are empty.
It also copies the marked public overview from `plugins/kmp/README.md` into
`README.md` and `crates/kmp-mcp/README.md`; surface-specific sections stay
separate. It deliberately clears the MCPB digest to a sentinel.

The Claude catalog `ref` moves here, with the manifests, and not later. It is
one of the candidate's input files, so bumping it after a candidate is built
necessarily invalidates that candidate: the tag must bind a candidate built
from the tree it is tagging. A catalog fixed at tagging time costs two
fifteen-minute builds.

Commit and push the version branch, then let the release helper dispatch and
watch `release.yml`, download and verify its twenty-two-file candidate, stamp the
exact MCPB digest into `server.json`, and validate the registry metadata:

```bash
bash scripts/release.sh candidate X.Y.Z
git add server.json
git commit -m "chore(release): seal X.Y.Z MCPB"
git push
```

Pass an existing workflow run ID as the optional second argument to resume a
candidate whose build was already dispatched. The helper fails closed when the
working tree is dirty, the branch was not pushed, the candidate inputs differ,
any of its twenty-two files is invalid, or the resulting Registry metadata fails.
There is no separate digest-stamping step to remember.

## Before tagging

```bash
bash scripts/ci/quality-gate.sh
bash scripts/ci/helm-lint.sh
cargo deny check advisories
```

The `Dockerfile` pins its bases by digest, so they do not pick up Debian's
fixes by themselves. Before a release, read the current digest of each and move
the ones that changed:

```bash
docker buildx imagetools inspect gcr.io/distroless/base-nossl-debian13:nonroot
docker buildx imagetools inspect gcr.io/distroless/cc-debian13:nonroot
docker buildx imagetools inspect rust:1.97.1-bookworm
```

Merge the reviewed version change and update local `main`. KMP owns both
marketplace catalogs in the same repository: `.agents/plugins/marketplace.json`
points Codex at `plugins/kmp` and carries no ref, while
`.claude-plugin/marketplace.json` points Claude Code at the annotated release
tag and the same subdirectory. Its `ref` already reads `vX.Y.Z` — the version
change owns it — so what happens here is verification, not a second bump: the
marketplace check proves that the future tag dereferences to the reviewed KMP
commit and that both hosts resolve byte-identical plugin trees.

This ordering keeps every advertised version installable. The public
`marketplace` branch continues to serve the previous release while the new
annotated tag and its checksummed assets become available. Publishing the catalog first would
make Claude Code run `git clone --branch` against a tag that does not exist and
would make the updater request engine assets that are not public yet.

Let the release script create and push the tag, binding the reviewed candidate
run into its provenance:

```bash
bash scripts/release.sh release X.Y.Z
```

The release command verifies both co-located catalogs and refuses a tag whose
tree differs from the reviewed snapshot. It also locates the newest successful
candidate whose version and release-input digest match `main`, verifies all
twenty-two files and records the reviewed candidate in the annotated tag. If no
candidate matches, tagging fails closed and names the release inputs that moved
since that candidate was built.

Wait until the GitHub release and its checksummed engine, plugin and
lexical-bridge assets are public. Only then advance the protected `marketplace` branch to that exact
release commit. Its check repeats Claude's literal `git clone --branch vX.Y.Z`
operation against the now-public annotated tag and verifies Codex/Claude tree
parity before the branch can move.

## Published artifacts

- `release.yml` builds one manual candidate; the version tag promotes those
  exact binaries, plugin packages and MCPB without compiling again;
- `plugin-package.yml` validates pull-request plugin changes and never
  publishes;
- `publish-distribution.yml` runs automatically only for a version tag and
  publishes the server image, Helm chart and crates.io dependency chain;
- `mcp-registry.yml` validates registry metadata and only publishes when the
  repository variable enables it.
- KMP's protected `marketplace` branch is the single public catalog for Codex
  and Claude Code and advances only after the matching tag and assets exist.
  CodeQL does not re-analyze that advance: `codeql.yml` is scoped to `main` and
  pull requests, and `marketplace` never receives a commit `main` has not
  already carried.

[`scripts/ci/publish-crates.sh`](../../scripts/ci/publish-crates.sh) owns the
crate publication order, skips versions already present, and waits until each
published version is visible in the crates.io index before publishing the
crates that depend on it: the API accepts an upload minutes before the index
cargo resolves against serves it, and a dependent published in that window
fails with "candidate versions found which didn't match" — which is how 0.25.0
left `kmp-mcp` off the registry while every crate beneath it was there. If a
publication still fails halfway, resume it from the tag: dispatch
`publish-distribution.yml` on `vX.Y.Z` with `resume_crates` set to `X.Y.Z`.
Never move a tag.

## After publishing: every storefront

A release reaches four storefronts, each published by a different job:

| Storefront | Published by | Lags when |
|:--|:--|:--|
| GitHub release and its 22 assets | `release.yml` promote | the candidate was not promoted |
| crates.io `kmp-mcp` | `publish-distribution.yml` publish-crates | the chain stopped halfway |
| MCP Registry `io.github.underpass-ai/kmp` | `mcp-registry.yml` publish | crates.io lagged, or `MCP_REGISTRY_PUBLISH` was off |
| `marketplace` branch | `release.sh publish` | the branch advance was interrupted |

```bash
bash scripts/release/storefronts.sh X.Y.Z
```

prints one line per storefront and exits non-zero when any of them lags. It
is read-only. `storefronts.yml` runs it once a day and on request (GitHub does
not start it for a release that `release.yml` creates with its own token), so a quiet failure turns a workflow red instead of waiting
for an install to find it. The crates.io lag is resumed as above; the
Registry is published by dispatching `mcp-registry.yml` on the tag once the
crate is there; the branch is advanced by `release.sh publish`, which does not
re-tag a version that is already tagged.

Contract files vendored inside publishable crates must match `api/`:

```bash
bash scripts/ci/check-vendored-contract.sh
bash scripts/ci/check-publish-chain.sh
```

Rollback means releasing a new patch that fixes or reverts the problem.
