FROM rust:1.97.1-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97 AS builder

RUN apt-get update \
    && apt-get install -y --no-install-recommends protobuf-compiler libprotobuf-dev ca-certificates tini \
    && rm -rf /var/lib/apt/lists/*

# The user the chart runs as, for a final image that has no useradd.
RUN mkdir -p /rootfs/etc /rootfs/home/kmp \
    && printf 'root:x:0:0:root:/root:/usr/sbin/nologin\nkmp:x:999:999:kmp:/home/kmp:/usr/sbin/nologin\n' > /rootfs/etc/passwd \
    && printf 'root:x:0:\nkmp:x:999:\n' > /rootfs/etc/group

WORKDIR /workspace

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY api ./api
COPY crates ./crates

RUN cargo build --locked --release \
    -p kmp-server --bin kmp-server \
    -p kmp-mcp-http --bin kmp-mcp-http \
    -p kmp-transport-grpc --bin runtime_reference_client

# Holds libgcc_s, the one library the binaries load that the final base lacks.
FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd AS libgcc

# Only what the binaries load: glibc, libgcc and the CA certificates. No shell,
# no package manager, no OpenSSL. The bases are pinned by digest;
# docs/development/releasing.md says when to move them.
FROM gcr.io/distroless/base-nossl-debian13:nonroot@sha256:a6d287ece9070d33e24682f426e24c95f3ee30ca5a5ffc0826d6be87aba0441b

COPY --from=libgcc /usr/lib/*-linux-gnu/libgcc_s.so.1 /usr/lib/
COPY --from=libgcc /var/lib/dpkg/status.d/libgcc-s1* /var/lib/dpkg/status.d/
COPY --from=builder /rootfs/etc/passwd /rootfs/etc/group /etc/
COPY --from=builder --chown=999:999 /rootfs/home/kmp /home/kmp
COPY --from=builder /usr/bin/tini-static /usr/bin/tini
COPY --from=builder /workspace/target/release/kmp-server /usr/local/bin/kmp-server
COPY --from=builder /workspace/target/release/kmp-mcp-http /usr/local/bin/kmp-mcp-http
COPY --from=builder /workspace/target/release/runtime_reference_client /usr/local/bin/runtime-reference-client
COPY LICENSE NOTICE THIRD_PARTY_NOTICES.md /usr/share/doc/kmp/
# The word table between languages (Apache-2.0), and beside the notices what it
# is made of.
COPY distribution/lexical-bridge/kmp-lexical-bridge.kmpb /usr/share/kmp/lexical-bridge.kmpb
COPY distribution/lexical-bridge/README.md /usr/share/doc/kmp/lexical-bridge.md

ENV KMP_SERVICE_NAME=kmp \
    KMP_GRPC_BIND=0.0.0.0:50054 \
    KMP_GRAPH_URI=neo4j://neo4j:7687 \
    KMP_DETAIL_URI=redis://valkey:6379 \
    KMP_SNAPSHOT_URI=redis://valkey:6379 \
    KMP_RUNTIME_STATE_URI=redis://valkey:6379 \
    KMP_EVENTS_PREFIX=rehydration \
    KMP_LEXICAL_BRIDGE=/usr/share/kmp/lexical-bridge.kmpb \
    NATS_URL=nats://nats:4222

EXPOSE 50054 8080

USER 999:999

ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/kmp-server"]
