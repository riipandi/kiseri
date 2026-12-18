# syntax=docker/dockerfile:1.7

# The `kiseri` command in a container: `docker build -f packaging/docker/Dockerfile -t kiseri .` from
# the repository root (`just docker-build`). Mount the project at /work; the image runs SQL migrations
# itself, while Rust migrations need the project's own binary and cargo, which the image lacks.

ARG RUST_VERSION=1.100.0
# Distroless tags: `nonroot` (default) or `debug-nonroot` (adds busybox for debugging).
ARG DISTROLESS_TAG=nonroot

FROM rust:${RUST_VERSION}-slim-trixie AS builder
ARG RUST_VERSION
# The image's toolchain wins over rust-toolchain.toml, which would download clippy and rustfmt.
ENV RUSTUP_TOOLCHAIN=${RUST_VERSION}
WORKDIR /usr/src
COPY --link . .
RUN --mount=type=cache,id=kiseri-cargo-registry,target=/usr/local/cargo/registry \
    --mount=type=cache,id=kiseri-cargo-target,target=/usr/src/target \
    cargo build --profile dist --locked -p kiseri-cli --features turso,libsql \
    && cp target/dist/kiseri /usr/local/bin/kiseri

# Distroless: glibc and CA certificates, no shell or package manager.
FROM gcr.io/distroless/cc-debian13:${DISTROLESS_TAG} AS runner
LABEL org.opencontainers.image.source="https://github.com/riipandi/kiseri"
LABEL org.opencontainers.image.description="The Kiseri command: migrations, seeds, and one-off queries"
LABEL org.opencontainers.image.licenses="MIT OR Apache-2.0"

COPY --from=builder --chown=root:root --chmod=0755 /usr/local/bin/kiseri /usr/local/bin/kiseri

WORKDIR /work
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/kiseri"]
