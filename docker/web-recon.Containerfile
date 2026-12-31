# Crenel Stage 4 (v4.0) — Hardened Web & Recon Container Pack
# Non-root (65532:65532), read-only rootfs friendly, zero ambient privileges.
FROM alpine:3.21

ARG VERSION="4.0.0"

LABEL org.opencontainers.image.title="crenel/web-recon" \
      org.opencontainers.image.description="Minimal non-root web & network reconnaissance pack for Crenel" \
      org.opencontainers.image.version="${VERSION}" \
      io.crenel.pack="web-recon" \
      io.crenel.hardened="non-root,read-only,cap-drop-all"

RUN apk add --no-cache \
      ca-certificates \
      curl \
      bind-tools \
      whois \
      openssl \
      nmap \
      nmap-scripts \
      jq \
    && rm -rf /var/cache/apk/* \
    && addgroup -g 65532 -S crenel \
    && adduser -u 65532 -G crenel -S -D -H -h /tmp -s /sbin/nologin crenel \
    && mkdir -p /workspace \
    && chown 65532:65532 /workspace \
    && find / -xdev \( -perm -4000 -o -perm -2000 \) -type f -exec chmod a-s {} + 2>/dev/null || true

ENV HOME=/tmp \
    TMPDIR=/tmp \
    PATH="/usr/local/bin:/usr/bin:/bin"

WORKDIR /workspace
USER 65532:65532

CMD ["nmap", "--version"]
