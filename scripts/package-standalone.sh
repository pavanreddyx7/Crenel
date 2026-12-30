#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
echo "[crenel] Building release binaries (creneld, crenel CLI, crenel-fabric-go)..."
cargo build --release --manifest-path "${ROOT_DIR}/Cargo.toml" -p creneld -p crenel-cli
(cd "${ROOT_DIR}/services/tool-fabric-go" && go build -o "${ROOT_DIR}/services/tool-fabric-go/crenel-fabric-go" .)

echo "[crenel] Building Tauri v2 .deb package..."
(cd "${ROOT_DIR}/apps/desktop" && npx tauri build --bundles deb)

echo "[crenel] Done! Artifacts:"
ls -lh "${ROOT_DIR}/target/release/creneld" \
       "${ROOT_DIR}/target/release/crenel" \
       "${ROOT_DIR}/services/tool-fabric-go/crenel-fabric-go" \
       "${ROOT_DIR}/apps/desktop/src-tauri/target/release/bundle/deb/"*.deb
