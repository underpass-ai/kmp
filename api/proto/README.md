# Proto Contracts

The Rehydration Kernel contracts live under
`api/proto/underpass/rehydration/kernel`.

Current public surface:

- `ContextQueryService`
- `ContextCommandService`
- `KernelMemoryService` (the canonical KMP contract: `Ingest`, `Wake`, `Ask`, `Goto`, `Near`, `Rewind`, `Forward`, `Trace`, `Inspect`, `Relate`, `Relabel`, `Condense`, `ReadNodes`, `ProjectVisual`)

Primary generic contract:

- package: `underpass.rehydration.kernel.v1beta1`
- anchor identifier: `root_node_id`
- graph-native nouns only: `node`, `relationship`, `detail`

Reference:

- [historical typed-service plan](https://github.com/underpass-ai/kmp/blob/v0.5.0/archive/docs/product/kernel-memory-service-grpc-plan.md)
- [`api/examples/kernel/v1beta1/grpc`](../examples/kernel/v1beta1/grpc)

Validation entrypoints:

```bash
cd api
buf lint

cd ..
bash scripts/ci/contract-gate.sh
```

`crates/kmp-proto` generates the Rust code at build time with
`tonic-prost-build`. The contract gate runs `buf lint` and `buf breaking`. It also freezes the generic boundary
against product-specific nouns, validates the reference fixtures, and runs the
proto descriptor tests.
