#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CRENEL_DAEMON_ADDR="${CRENEL_DAEMON_ADDR:-127.0.0.1:47821}"
export CRENEL_FABRIC_ADDR="${CRENEL_FABRIC_ADDR:-127.0.0.1:47822}"
export CRENEL_PROXY_ADDR="${CRENEL_PROXY_ADDR:-127.0.0.1:8080}"
export CRENEL_REQUIRE_CSRF="${CRENEL_REQUIRE_CSRF:-1}"

if [[ "${XDG_SESSION_TYPE:-}" == "wayland" ]] || [[ -n "${VIRTUAL_MACHINE:-}" ]] || (command -v systemd-detect-virt >/dev/null 2>&1 && systemd-detect-virt -q 2>/dev/null); then
  export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
  export WEBKIT_DISABLE_COMPOSITING_MODE="${WEBKIT_DISABLE_COMPOSITING_MODE:-1}"
  export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
fi

pids=()
cleanup() {
  for pid in "${pids[@]:-}"; do
    pkill -TERM -P "$pid" 2>/dev/null || true
    kill -TERM "$pid" 2>/dev/null || true
  done
}
trap cleanup EXIT INT TERM

if [[ -x "${ROOT_DIR}/services/tool-fabric-go/crenel-fabric-go" ]]; then
  echo "[crenel] Starting Go Tool Fabric (${CRENEL_FABRIC_ADDR}) + MITM Proxy (${CRENEL_PROXY_ADDR})"
  "${ROOT_DIR}/services/tool-fabric-go/crenel-fabric-go" &
  pids+=($!)
elif command -v go >/dev/null 2>&1 && [[ -d "${ROOT_DIR}/services/tool-fabric-go" ]]; then
  echo "[crenel] Starting Go Tool Fabric (${CRENEL_FABRIC_ADDR}) + MITM Proxy (${CRENEL_PROXY_ADDR})"
  (cd "${ROOT_DIR}/services/tool-fabric-go" && go run .) &
  pids+=($!)
fi

echo "[crenel] Starting creneld on http://${CRENEL_DAEMON_ADDR}"
if [[ -x "${ROOT_DIR}/target/debug/creneld" ]]; then
  "${ROOT_DIR}/target/debug/creneld" &
else
  (cd "${ROOT_DIR}" && cargo run -p creneld) &
fi
pids+=($!)

echo "[crenel] Launching native Tauri v2 desktop window..."
cd "${ROOT_DIR}/apps/desktop"
npx tauri dev
