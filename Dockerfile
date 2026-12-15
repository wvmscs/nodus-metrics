# SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
# SPDX-License-Identifier: GPL-3.0-or-later
# ghcr.io/wvmscs/nodus-metrics: the agent, the open data writer and the collector of the
# voluntary reports, in one image. Built for each platform on the machine's own
# architecture, by cross-compilation: no emulation (no QEMU). The last stage runs nothing
# (no RUN): it only copies files.
#
#   docker buildx build --platform linux/amd64,linux/arm64 -t ghcr.io/wvmscs/nodus-metrics .
#   docker buildx build --target binaries --output type=local,dest=dist .   # the binaries
FROM --platform=$BUILDPLATFORM rust:1.92-slim-bookworm AS build
ARG BUILDARCH
ARG TARGETARCH
# The commit shown by --version (build/version.rs), given by the image build.
ARG SOURCE_COMMIT=
COPY xcargo /usr/local/bin/xcargo
RUN set -e; \
    case "$TARGETARCH" in \
      amd64) a=x86_64 ;; arm64) a=aarch64 ;; \
      *) echo "unsupported platform: $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    echo "$a" > /target-arch; \
    cross=""; \
    if [ "$TARGETARCH" != "$BUILDARCH" ]; then \
      cross="gcc-$(echo "$a" | tr _ -)-linux-gnu libc6-dev-$TARGETARCH-cross"; \
    fi; \
    apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates $cross \
    && rm -rf /var/lib/apt/lists/*; \
    rustup target add "$a-unknown-linux-gnu"
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY build ./build
COPY crates ./crates
COPY deploy/public/opendata ./deploy/public/opendata
COPY deploy/private/vmagent ./deploy/private/vmagent
RUN xcargo build --release --locked \
    && mkdir -p /out /data \
    && for b in nodus-metrics-agent nodus-metrics-opendata nodus-metrics-collector; do \
         cp "target/$(cat /target-arch)-unknown-linux-gnu/release/$b" /out/; \
       done

# The binaries alone (Linux, glibc 2.36 or later).
FROM scratch AS binaries
COPY --from=build /out/ /

FROM debian:bookworm-slim
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /out/ /usr/local/bin/
COPY --from=build --chown=10001:10001 /data /data
COPY --from=build --chown=10001:10001 /data /srv
COPY entrypoint.sh /usr/local/bin/nm-entrypoint
# Starts as root to prepare /data and /srv, then runs the program as uid 10001.
ENV HOME=/data
WORKDIR /data
ENTRYPOINT ["nm-entrypoint"]
CMD ["nodus-metrics-agent", "run", "--config", "/etc/nm/agent.toml"]
