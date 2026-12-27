# Enterprise deployment and operations

The supported assembled deployment is the Helm chart at
[`distribution/charts/kmp`](../../distribution/charts/kmp/). The OCI image at
`ghcr.io/underpass-ai/kmp` contains `kmp-server`, `kmp-mcp-http` and the
reference gRPC client; its default entrypoint is `kmp-server`.

## Required decisions

Before rendering a production release, choose:

1. an immutable image tag or digest;
2. externally operated or chart-managed development instances of Neo4j,
   Valkey and NATS;
3. a Kubernetes Secret containing all connection URIs;
4. disabled, server TLS or mutual TLS for kernel gRPC;
5. whether the optional authenticated HTTP MCP gateway is required;
6. an OTLP destination and log collection policy;
7. persistence, backup and recovery policies for every stateful dependency.

`values.yaml` is the configuration schema. The chart rejects missing images,
mutable `latest` outside explicit development mode, and inline connection URIs
outside explicit development mode.

## Validate the chart

```bash
bash scripts/ci/helm-lint.sh
```

For a disposable render using the repository's development values:

```bash
helm template kmp distribution/charts/kmp \
  --namespace kmp \
  -f distribution/charts/kmp/values.dev.yaml
```

Development values are not production defaults.

## Try it in a scratch namespace

The chart can bring its own Neo4j, Valkey and NATS, for a trial and nothing
more. Save this as `trial.yaml`, with a password of your own (8 characters or
more):

```yaml
image: {tag: v1.2.2}
development: {allowInlineConnections: true}
neo4j: {enabled: true, auth: "neo4j/<password>"}
valkey: {enabled: true}
nats: {enabled: true}
```

The three bundled services ask for the `local-path` storage class; name yours in
`neo4j.persistence.storageClass`, `valkey.persistence.storageClass` and
`nats.persistence.storageClass` if it is another.

```bash
helm upgrade --install kmp distribution/charts/kmp \
  --namespace kmp-trial --create-namespace --values trial.yaml --wait
kubectl -n kmp-trial port-forward svc/kmp 50054:50054
```

In another terminal, point a local `kmp-mcp` at it with
`KMP_MCP_BACKEND=grpc` and `KMP_KERNEL_GRPC_ENDPOINT=http://127.0.0.1:50054`.
This trial has no TLS: keep it inside the port-forward. `helm uninstall` leaves
the Neo4j volume claim behind; deleting the namespace removes everything.

## Deploy explicit production values

```bash
helm template kmp distribution/charts/kmp \
  --namespace kmp \
  --values <your-values.yaml> \
  --set image.tag=vX.Y.Z

helm upgrade --install kmp distribution/charts/kmp \
  --namespace kmp --create-namespace \
  --values <your-values.yaml> \
  --set image.tag=vX.Y.Z \
  --atomic --wait
```

Do not reuse `values.underpass-runtime*.yaml` unchanged: those files describe
one Underpass environment, not a portable production policy.

The repository deployment workflow calls
[`scripts/ci/deploy-kubernetes.sh`](../../scripts/ci/deploy-kubernetes.sh),
which requires an image tag or digest and supports server-side dry runs.

## Verify

- render and lint the chart;
- run [`scripts/ci/kubernetes-transport-smoke.sh`](../../scripts/ci/kubernetes-transport-smoke.sh)
  for the gRPC transport boundary, in a scratch namespace: it installs its own
  temporary releases ([variables](../runbooks/enterprise-deployment.md#6-verify-the-release));
- run [`scripts/ci/mcp-http-live-smoke.sh`](../../scripts/ci/mcp-http-live-smoke.sh)
  when HTTP MCP is enabled;
- enable and run Helm tests only against an environment intended for live
  validation;
- verify application behavior before switching agent endpoints.

The chart's values and templates are authoritative.

## Data movement

Do not copy local embedded-store files into enterprise storage. Export the
local event bundle, plan canonical ingest, verify about coverage, temporal
ordering, relations and evidence in the deployed kernel, and retain the source
until the migration is accepted.

## Server data directory

The kernel writes one file of its own: `telemetry-salt`, the random key of the
Ask and Wake log fingerprints, in `KMP_DATA_DIR` (the chart mounts
`serverData.mountPath`, `/var/lib/kmp`). It is created on first use with mode
0600, is never logged and is not memory: the memory stays in Neo4j, Valkey and
NATS. `serverData.persistence` (on by default, 64Mi, `ReadWriteOnce`) keeps it
across restarts so fingerprints stay comparable; with it off, each pod starts a
new salt. With `replicaCount > 1`, give it a `ReadWriteMany` class. Rotating the
salt is deleting the file; fingerprints before and after stop comparing.
`KMP_TELEMETRY_SALT_PATH` overrides the location. Outside the chart the default
is `$XDG_DATA_HOME/kmp/server` (`~/.local/share/kmp/server`).

## Word table between languages

`kmp_ask` and `kmp_relate` cross languages with a word table of 13 MB, read once
at startup and kept in memory. The first of these that is set or exists wins:

| Place | When |
|:--|:--|
| `KMP_LEXICAL_BRIDGE` | A path, or `none` for no table. The image sets it to its own copy, `/usr/share/kmp/lexical-bridge.kmpb`. |
| `<KMP_DATA_DIR>/lexical-bridge.kmpb` | Only while `KMP_LEXICAL_BRIDGE` is unset or empty, as when `kmp-server` runs outside the image. |

In the chart, `config.lexicalBridge` sets the variable; empty, the default,
leaves the image's table in place.

A file that `KMP_LEXICAL_BRIDGE` names and that cannot be read, or is not a
table, stops the server at startup with the reason. A broken file in the data
directory is ignored with a warning. The `kmp_store_config` log line for
`lexical-bridge.kmpb` says what happened: `loaded` with the path and the number
of words, `absent`, `disabled` or `ignored`.

## Upgrades and rollback

Pin releases, render the exact values, and use Helm's atomic upgrade behavior
where appropriate. Application rollback does not replace backup and recovery
plans for Neo4j, Valkey and NATS. Released images and charts are immutable;
publish a new patch instead of moving a release tag.
