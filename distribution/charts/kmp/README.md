# KMP on Kubernetes

KMP is a memory for AI agents. It keeps decisions with their evidence and dates
as typed relations, and answers `UNKNOWN` when nothing stored supports a reply.

This chart runs `kmp-server`, one memory shared by agents on several machines.

> **Experimental.** The server, its gRPC API and its storage adapters are
> outside the [1.0 compatibility promise](https://github.com/underpass-ai/kmp/blob/main/docs/stability.md).
> For one person on one machine, use
> [KMP without a server](https://github.com/underpass-ai/kmp/blob/main/docs/install.md):
> one binary and a SQLite file.

## What it needs

- Helm 3.8 or later, and amd64 nodes. The image is published for linux/amd64
  only.
- Neo4j, Valkey and NATS with JetStream. Bring your own; the chart can also
  start all three for a trial.

## Try it

Save this as `trial.yaml`. Put the chart version you are installing in
`image.tag`, with a `v` in front, and a password of your own (8 characters or
more):

```yaml
image: {tag: vX.Y.Z}
development: {allowInlineConnections: true}
neo4j: {enabled: true, auth: "neo4j/<password>"}
valkey: {enabled: true}
nats: {enabled: true}
```

The three bundled services ask for the `local-path` storage class. If yours has
another name, set `neo4j.persistence.storageClass`,
`valkey.persistence.storageClass` and `nats.persistence.storageClass`.

```bash
helm upgrade --install kmp oci://ghcr.io/underpass-ai/charts/kmp --version X.Y.Z \
  --namespace kmp-trial --create-namespace --values trial.yaml --wait
kubectl -n kmp-trial port-forward svc/kmp 50054:50054
```

Then point a local [`kmp-mcp`](https://github.com/underpass-ai/kmp/blob/main/docs/install.md)
at it:

```bash
KMP_MCP_BACKEND=grpc KMP_KERNEL_GRPC_ENDPOINT=http://127.0.0.1:50054 kmp-mcp
```

The trial has no TLS, so keep it inside the port-forward. `helm uninstall`
leaves the Neo4j volume claim behind; deleting the namespace removes everything.

## Run it for real

The default values refuse to install: they name no image and no connections.
Set at least these:

| Value | What it is |
|:--|:--|
| `image.tag` or `image.digest` | A released version. `latest` is refused outside development. |
| `secrets.existingSecret` | A Secret with `graphUri`, `detailUri`, `snapshotUri`, `runtimeStateUri` and `natsUrl`. |
| `tls.mode`, `tls.existingSecret` | `disabled` (the default), `server` or `mutual` TLS for gRPC. |
| `serverData.persistence` | A 64Mi volume for the server's log salt, on by default. |
| `mcpHttp.enabled` | The optional MCP over HTTP gateway. It needs an OIDC issuer and mutual TLS to the server. |

Mutual TLS checks certificates; it is not a full authorization policy. Read the
[security boundary](https://github.com/underpass-ai/kmp/blob/main/docs/enterprise/security.md)
before exposing an endpoint, and
[deployment and operations](https://github.com/underpass-ai/kmp/blob/main/docs/enterprise/operations.md)
for upgrades and recovery.

## What the server does not do yet

- The optional local encoder and the Jev judges run only without a server.
- `kmp_curate` and `kmp_summaries_audit` are not available through it.
- Moving a local memory to the server is a separate, checked import. Changing
  the endpoint does not copy anything.

Apache-2.0. Source, issues and changelog:
[underpass-ai/kmp](https://github.com/underpass-ai/kmp).
