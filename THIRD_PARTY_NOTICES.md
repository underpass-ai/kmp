# Third-Party Notices

This file calls out notable direct dependencies and assets that KMP ships or
builds against. [`Cargo.lock`](./Cargo.lock) is the authoritative resolved Rust
dependency graph; published crates declare their SPDX license metadata, while
the repository and binary distributions carry the project license text. This
summary is not an SBOM.

We are grateful to their authors and contributors.

## Runtime Dependencies

| Crate | License | Purpose |
|-------|---------|---------|
| [async-nats](https://crates.io/crates/async-nats) | Apache-2.0 | NATS client and JetStream |
| [axum](https://crates.io/crates/axum) | MIT | HTTP server of the MCP gateway |
| [jsonwebtoken](https://crates.io/crates/jsonwebtoken) | MIT | Token checks of the MCP gateway |
| [neo4rs](https://crates.io/crates/neo4rs) | MIT | Neo4j graph database driver |
| [opentelemetry](https://crates.io/crates/opentelemetry) | Apache-2.0 | OpenTelemetry API |
| [opentelemetry-otlp](https://crates.io/crates/opentelemetry-otlp) | Apache-2.0 | OTLP trace exporter |
| [opentelemetry_sdk](https://crates.io/crates/opentelemetry_sdk) | Apache-2.0 | OpenTelemetry SDK |
| [prost](https://crates.io/crates/prost) | Apache-2.0 | Protocol Buffers |
| [rust-stemmers](https://crates.io/crates/rust-stemmers) | MIT/BSD-3-Clause | Snowball stemming for recall across word forms |
| [reqwest](https://crates.io/crates/reqwest) | MIT/Apache-2.0 | HTTP client |
| [rusqlite](https://crates.io/crates/rusqlite) | MIT | Embedded store; bundles SQLite, which is in the public domain |
| [serde](https://crates.io/crates/serde) | MIT/Apache-2.0 | Serialization framework |
| [serde_json](https://crates.io/crates/serde_json) | MIT/Apache-2.0 | JSON serialization |
| [serde-saphyr](https://crates.io/crates/serde-saphyr) | MIT/Apache-2.0 | YAML parsing in the evaluation test kit |
| [tiktoken-rs](https://crates.io/crates/tiktoken-rs) | MIT | BPE tokenizer (cl100k_base) |
| [tokio](https://crates.io/crates/tokio) | MIT | Async runtime |
| [tokio-rustls](https://crates.io/crates/tokio-rustls) | MIT/Apache-2.0 | TLS for Tokio |
| [tonic](https://crates.io/crates/tonic) | MIT | gRPC framework |
| [tonic-prost](https://crates.io/crates/tonic-prost) | MIT | Protocol Buffers codec for tonic |
| [tracing](https://crates.io/crates/tracing) | MIT | Structured diagnostics |
| [tracing-opentelemetry](https://crates.io/crates/tracing-opentelemetry) | MIT | OpenTelemetry bridge for tracing |
| [tracing-subscriber](https://crates.io/crates/tracing-subscriber) | MIT | Tracing output formatting |

## Build Dependencies

| Crate | License | Purpose |
|-------|---------|---------|
| [tonic-prost-build](https://crates.io/crates/tonic-prost-build) | MIT | gRPC code generation |

## Vendored Web Assets

| Library | License | Purpose |
|---------|---------|---------|
| [three.js](https://threejs.org) 0.180.0, with its OrbitControls add-on | MIT, © 2010-2025 three.js authors (full text below) | WebGL renderer for the embedded memory viewer; one vendored bundle, hash-pinned and supply-chain-verified in `crates/kmp-viewer/ui/vendor/VENDOR.md` |

## Shipped Assets

| Asset | License | Purpose |
|-------|---------|---------|
| [`distribution/lexical-bridge/kmp-lexical-bridge.kmpb`](./distribution/lexical-bridge/README.md) | Apache-2.0 | The lexical-bridge table `kmp-mcp setup` installs and the server image carries: vectors derived from [`sentence-transformers/static-similarity-mrl-multilingual-v1`](https://huggingface.co/sentence-transformers/static-similarity-mrl-multilingual-v1) (Apache-2.0); word list drawn from that model's [`bert-base-multilingual-uncased`](https://huggingface.co/google-bert/bert-base-multilingual-uncased) tokenizer vocabulary and from the [`sentence-transformers/LaBSE`](https://huggingface.co/sentence-transformers/LaBSE) tokenizer vocabulary (both Apache-2.0, Google). Provenance, revisions and measurements are recorded beside the file. |

## Dev/Test Dependencies

| Crate | License | Purpose |
|-------|---------|---------|
| [tempfile](https://crates.io/crates/tempfile) | MIT/Apache-2.0 | Temporary files for tests |

## License texts

### three.js 0.180.0

The `kmp-mcp` binary embeds three.js in the ChronoLoom viewer. Its license, as
shipped in the npm package and in `crates/kmp-viewer/ui/vendor/THREE-LICENSE`:

```text
The MIT License

Copyright © 2010-2025 three.js authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```
