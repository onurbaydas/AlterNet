# syntax=docker/dockerfile:1
# AlterNet node for servers. See bootstrap/README.md for how to run it.

# Keep this version equal to rust-toolchain.toml.
FROM rust:1.96.0-bookworm@sha256:5e2214abe154fe26e39f64488952e5c991eeed1d6d6da7cc8381ae83927f0cfc AS build
WORKDIR /src
# Link liblzma statically, so the runtime image needs no extra libraries.
ENV LZMA_API_STATIC=1

# Dependencies first: this layer is reused until a manifest changes. Cargo wants
# every workspace member to exist, so empty sources stand in for the real ones.
COPY Cargo.toml Cargo.lock ./
COPY alternet-core/Cargo.toml alternet-core/
COPY alternet-cli/Cargo.toml alternet-cli/
COPY alternet-node/Cargo.toml alternet-node/
COPY alternet-browser/src-tauri/Cargo.toml alternet-browser/src-tauri/
COPY libp2p-community-tor libp2p-community-tor
RUN for dir in alternet-core alternet-cli alternet-node alternet-browser/src-tauri; do \
        mkdir -p "$dir/src" \
        && touch "$dir/src/lib.rs" \
        && echo 'fn main() {}' > "$dir/src/main.rs" || exit 1; \
    done \
    && cargo build --release --locked -p alternet-node \
    && rm -r alternet-core/* alternet-node/*

COPY alternet-core alternet-core
COPY alternet-node alternet-node
# Cargo compares modification times; the copies may be older than the stand-ins.
RUN find alternet-core alternet-node -name '*.rs' -exec touch {} + \
    && cargo build --release --locked -p alternet-node

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
RUN useradd --system --uid 10001 --user-group --no-create-home \
        --home-dir /var/lib/alternet --shell /usr/sbin/nologin alternet \
    && install -d -m 0700 -o alternet -g alternet /var/lib/alternet
COPY --from=build /src/target/release/alternet-node /usr/local/bin/alternet-node
# Fails the build if a shared library is missing.
RUN alternet-node --version

USER alternet
# Local discovery and port forwarding do not work from inside a container.
ENV ALTERNET_DATA_DIR=/var/lib/alternet \
    ALTERNET_MDNS=false \
    ALTERNET_UPNP=false \
    NO_COLOR=1
VOLUME ["/var/lib/alternet"]
EXPOSE 4001/tcp 4001/udp
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s --retries=3 \
    CMD ["alternet-node", "--healthcheck"]
ENTRYPOINT ["alternet-node"]
