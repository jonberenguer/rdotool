# syntax=docker/dockerfile:1.7
#
# Build with BuildKit and emit binaries straight into ./build on the host:
#
#   docker buildx build --output=type=local,dest=build .
#
# (Or with the classic CLI:  DOCKER_BUILDKIT=1 docker build --output build . )
#
# That produces:
#   build/rdotool
#   build/rdotoold
#
# Both are dynamically linked against glibc. To run them on the target host,
# the host's glibc must be >= the builder's. If the target system runs an
# older distro, switch the builder image to one with an older glibc (e.g.
# debian:bullseye-slim plus rustup), or build a static MUSL target — see
# the commented section at the bottom of this file.

ARG RUST_VERSION=1.86

FROM rust:${RUST_VERSION}-slim-bookworm AS builder

WORKDIR /src

# Prime the dependency cache. Copy only the manifests first, build a no-op
# version of each binary, then drop in the real sources. This keeps cargo
# from re-downloading and recompiling crates every time application code
# changes.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src/bin src/commands src/backend && \
    echo 'fn main() {}'                  > src/bin/rdotool.rs && \
    echo 'fn main() {}'                  > src/bin/rdotoold.rs && \
    echo 'fn main() {}'                  > src/bin/rdotool_agent.rs && \
    echo '// placeholder for cache prime' > src/lib.rs && \
    cargo build --release --bins --locked --features uinput-daemon && \
    rm -rf src

COPY src ./src

# Build all three binaries. `rdotool` (client) has no feature
# requirements; `rdotool-agent` (libei translator) needs
# `libei-agent`; `rdotoold` (uinput translator) needs
# `uinput-daemon`. `--locked` fails if Cargo.lock would change,
# keeping the build deterministic.
RUN find src -name '*.rs' -exec touch {} + && \
    cargo build --release --bins --locked --features uinput-daemon && \
    strip target/release/rdotool target/release/rdotoold target/release/rdotool-agent

# Final stage: nothing but the three binaries. With --output=type=local
# this stage is materialised straight into the host's `build/` directory.
FROM scratch AS export
COPY --from=builder /src/target/release/rdotool        /rdotool
COPY --from=builder /src/target/release/rdotoold       /rdotoold
COPY --from=builder /src/target/release/rdotool-agent  /rdotool-agent

# ---------------------------------------------------------------------------
# Static MUSL variant (uncomment to use):
#
#   FROM rust:${RUST_VERSION}-alpine AS builder
#   RUN apk add --no-cache musl-dev
#   ENV RUSTFLAGS="-C target-feature=+crt-static"
#   ... (rest of the build is identical, target is x86_64-unknown-linux-musl)
#
# Static binaries are larger but run on any modern x86_64 Linux without
# matching glibc versions.
# ---------------------------------------------------------------------------
