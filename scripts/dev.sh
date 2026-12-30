#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CRENEL_DAEMON_ADDR="${CRENEL_DAEMON_ADDR:-127.0.0.1:47821}"

if [[ "${XDG_SESSION_TYPE:-}" == "wayland" ]] || [[ -n "${VIRTUAL_MACHINE:-}" ]]; then
  export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
fi

pids=()
cleanup() {
  for pid in "${pids[@]:-}"; do
    pkill -TERM -P "$pid" 2>/dev/null || true
    kill -TERM "$pid" 2>/dev/null || true
  done
}
trap cleanup EXIT INT TERM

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
