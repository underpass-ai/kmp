# Distribution

Release and deployment assets that ship KMP live here.

- [`charts/kmp/`](charts/kmp/) — the current optional Kubernetes Helm chart;
- [`lexical-bridge/`](lexical-bridge/) — the lexical-bridge table every
  release publishes, `kmp-mcp setup` installs and the server image carries, with
  its checksum and its provenance;
- [`mcpb/`](mcpb/) — the packaged MCP distribution.

Where each published artifact is listed, how it gets there and what is still
submitted by hand: [Distribution channels](../docs/development/distribution-channels.md).

Historical standalone Kubernetes manifests remain available in Git history
and are not a supported deployment path. See
[Enterprise KMP](../docs/enterprise/README.md) for the current shared KMP
topology.
