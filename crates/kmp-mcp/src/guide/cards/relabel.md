`kmp_relabel` changes the labels of one stored memory without rewriting it.
Name the `about`, the memory `ref`, the `observed_at` of the change, a `why`,
and `add` and/or `remove` as `{key:[values]}`. Omit `actor` to be recorded
under the MCP client's name.

```json
{"about":"project:sample","ref":"<returned-ref>","observed_at":"2026-09-02T10:00:00Z","why":"R2 assigns the failure to the storage team.","add":{"team":["storage"]}}
```

Name pairs, never coordinates: the kernel reads the memory's coordinates and
the catalogue itself. A label added late takes the memory's own clocks: it
corrects how the memory is filed, so reads at any position, earlier ones too,
find it under the new label and not under the one taken off. The change's own
instant and your `why` stay on the edge it adds (`method: kmp_relabel`). Text, evidence, clocks and
relations stay as they were. Refused, naming what the memory stands in: a label
it already has, one it lacks, or its last label. `options.dry_run` writes
nothing. Reuse an
existing key/value from the wake catalogue; `options` confirms a new resembling
label. Replay with the same `idempotency_key`.

More: `guide:kmp-agent:example:dimensional-memberships`.
