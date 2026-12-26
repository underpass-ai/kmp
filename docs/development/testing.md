# Testing

The normal Rust checks cover the product's default SQLite engine. The SQLite
consumer job adds feature-enabled conformance, `cargo install` and the two-host
launcher scenario; it does not repeat the full adapter/MCP test suites or Clippy.
Documentation about unsupported migration commands is maintained with the
product docs, without a CI text-search gate.

Plugin validation keeps its real-host checks for integration-test changes.
The Windows job skips compilation and packaging when the diff contains only
crate integration tests or developer docs; runtime, plugin, build and unknown
paths retain the Windows check.

The pull-request gate is defined by
[`.github/workflows/quality-gate.yml`](../../.github/workflows/quality-gate.yml).
Do not infer current coverage from archived testing prose.

## Select local checks for the change

For documentation, use the focused checks in [Contributing](../../CONTRIBUTING.md)
and the [agent surface procedure](agent-surface.md) when installed guidance
changes. The commands below cover broader Rust and retrieval changes; a full
workspace test or retrieval baseline is not a quick prose check.

```bash
cargo fmt --all -- --check
cargo test --workspace --locked
python3 scripts/ci/kmp-capability-contract.py
bash scripts/ci/retrieval-baseline.sh   # kmp_ask against the judged retrieval collection, then it and the bridge stress cases with the shipped table; refresh with RETRIEVAL_BASELINE=write
bash scripts/ci/relate-baseline.sh      # kmp_relate against the judged relate collection; refresh with RELATE_BASELINE=write
bash scripts/ci/jev-baseline.sh         # TypeSafe Jev with KMP on the judged corpus, replayed from its cassette; see jev-evaluation.md
```

CI does not run the three baseline scripts; run them locally.

Run clippy before proposing Rust changes:

```bash
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Crates.io documentation is a public build, not a README preview:

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
```

The aggregate local gate is:

```bash
bash scripts/ci/quality-gate.sh
```

It is more expensive than the focused commands and should be used in
proportion to the change.

### Multi-passage retrieval regressions

The judged Ask baseline from #467 remains a relevance control. Supplement it
with `cargo test --locked -p kmp-testkit --test retrieval_proof_support -- --nocapture`
when changing temporal proof selection or its projection. The self-contained
source fixture is written through MCP; required passage judgments stay outside
that write. A passage counts only when both its body and source evidence arrive,
not when a group merely names its ref. `has_complete_support_at(k)` requires
every judged passage within the cutoff; it does not establish a true answer.

Controls compare optional dependencies at an identical byte ceiling, retain
two scoped identities without inventing equivalence, preserve the boundary-time
qualifier, and recover the same sources through bounded native continuations.
Hard labels can hide both a source and its relation: zero structural omissions
does not imply semantic sufficiency. The unfiltered control must still reach
the source. The 5,000-byte page ceiling stresses reconstruction and is not a
recommended reader policy. These are deterministic regressions, not an agent
benchmark. No extra CI job or quality floor is added.

## Pull-request routing

CI computes changed paths once with `scripts/ci/quality-gate-plan.py`. Rust
changes expand through the workspace's reverse dependency graph, so a crate
and its consumers are checked without retesting unrelated crates. Plugin,
container, Helm and publication contracts have independent routes. Prose-only
changes have no documentation gate and do not activate the Rust test job.

Rust tests run once with LLVM coverage instrumentation. The unit job and
most live integration jobs upload an LCOV fragment; the final `coverage` job only merges
those artifacts and enforces the line threshold. It does not compile code,
start containers or execute a second test suite.

The threshold is per crate, not per run. A single aggregate percentage is only
meaningful over a fixed denominator, and the router deliberately narrows the
plan — so the aggregate silently became "whatever the router selected", and a
plan narrowed to one crate held that crate to a bar calibrated on the whole
workspace. Holding every crate to the bar on its own is strictly stronger: an
under-tested crate can no longer hide behind a well-tested one. A crate cannot
lose coverage this way either, because the plan that reaches a crate always
includes every package whose tests can reach it.

Enforcement follows the plan: a crate the router did not select is measured
but not judged, because its lines were covered only incidentally by tests
that never claimed to prove it. The full matrix judges every crate.

Crates already under the bar carry a recorded floor in
[`coverage-floors.tsv`](./coverage-floors.tsv). A floor may rise freely and the
gate says when one can; lowering one is a reviewed change that says why. Refresh
the record deliberately, never to make a red build green:

```bash
COVERAGE_FLOOR_BASELINE=write bash scripts/ci/rust-coverage.sh dist/coverage
```

`Cargo.toml`, `Cargo.lock`, the toolchain, the quality workflow and the router
itself deliberately select the full matrix. An unclassified path does the
same: optimization may skip proven-unrelated work, but uncertainty never does.
`workflow_dispatch` remains the explicit way to request a full gate.

Inspect a proposed route locally without running it:

```bash
python3 scripts/ci/quality-gate-plan.py --path crates/kmp-adapter-valkey/src/lib.rs
python3 scripts/ci/quality-gate-plan.py --path docs/architecture/README.md
python3 scripts/ci/quality-gate-plan.py --self-test
```

## Embedded gates

```bash
bash scripts/ci/embedded-binary-gates.sh
bash scripts/ci/embedded-sqlite-gates.sh
```

These enforce the installable binary boundary, store conformance and
concurrent SQLite use. Crash recovery is covered by the tests of
`kmp-adapter-embedded`.

`embedded-binary-gates.sh` also builds the MCP in release, strips a copy and
prints its size in bytes in the job log and summary. The size is
informational: no fixed ceiling blocks a change. Compare the same target,
toolchain and profile before attributing a difference to a change, and review
an increase together with the code, dependency and asset changes behind it.
The build, the MCP's forbidden dependencies, the embedded kernel's
observability isolation and the presence of SQLite remain hard checks of the
same script; a failure there needs its cause fixed.

## Infrastructure integration

The dedicated scripts under `scripts/ci/` own each live dependency test:

```bash
bash scripts/ci/integration-valkey.sh
bash scripts/ci/integration-neo4j.sh
bash scripts/ci/integration-nats.sh
bash scripts/ci/integration-conformance.sh
bash scripts/ci/integration-agentic-context.sh
bash scripts/ci/integration-agentic-event-context.sh
bash scripts/ci/integration-kernel-full-journey.sh
bash scripts/ci/integration-kernel-full-journey-tls.sh
bash scripts/ci/integration-mcp-real-kernel.sh
bash scripts/ci/container-image.sh
bash scripts/ci/helm-lint.sh
```

They require the tools and container runtime appropriate to the selected
test. Do not run every infrastructure or model-backed test for a documentation
change.

## Live E2E

Run `scripts/e2e/regen.sh` before an authorized live-cluster E2E. It is a
preflight, not permission to mutate a cluster. Cluster changes require the
specific deployment authority and credentials supplied for that environment.

## Scratch and evidence

Keep disposable test output under the repository's ignored `tmp/` directory
and remove it after the run. `target/` and `tmp/` are not evidence. Generated
evidence (traces, captures, measurement runs) goes in the ignored artifacts
directory at the repository root: `.gitignore` excludes it and nothing there is
tracked. A document that cites a measurement states its number with the commit
and date it was taken on, not a path into that directory.

## Reviewing agent documentation

Review routing, examples and wording in the guide as documentation. CI does
not test an agent by searching for sentences in Markdown or replaying tool
traces already written in a JSON fixture. Use the existing native tests for
runtime behavior and guide synchronization; keep editorial recommendations
informative.
