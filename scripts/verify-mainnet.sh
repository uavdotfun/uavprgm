#!/usr/bin/env bash
# Local verified-build + Explorer approval (requires Docker Desktop / Docker Engine)
# Docs: https://github.com/solana-foundation/solana-verifiable-build
set -euo pipefail
PROGRAM_ID="${1:-v9DVwqdCRrVt9xCcj5iVuJP4xzNM7ZjbbHatvy2QuAV}"
REPO_URL="${2:-https://github.com/uavdotfun/uavprgm}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
KP="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/target/deploy/treasury-keypair.json"
export PATH="$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"

if ! command -v docker >/dev/null 2>&1; then
  echo "ERROR: Docker yok. Docker Desktop kur (WSL2 backend), sonra tekrar calistir."
  echo "https://docs.docker.com/desktop/setup/install/windows-install/"
  exit 1
fi
if ! docker info >/dev/null 2>&1; then
  echo "ERROR: Docker calismiyor. Docker Desktop'i ac."
  exit 1
fi
if ! command -v solana-verify >/dev/null 2>&1; then
  cargo install solana-verify --locked --force
fi

HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
RPC="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
UPLOADER="$(solana-keygen pubkey "$KP")"

echo "== on-chain hash =="
solana-verify get-program-hash --url "$RPC" "$PROGRAM_ID" || true

echo "== deterministic build =="
cd "$ROOT"
solana-verify build --library-name uav_fun \
  --base-image solanafoundation/solana-verifiable-build:3.1.14
LOCAL_HASH="$(solana-verify get-executable-hash target/deploy/uav_fun.so)"
echo "local_hash=$LOCAL_HASH"

CHAIN_HASH="$(solana-verify get-program-hash --url "$RPC" "$PROGRAM_ID" || true)"
echo "chain_hash=$CHAIN_HASH"
if [ -n "${CHAIN_HASH:-}" ] && [ "$LOCAL_HASH" != "$CHAIN_HASH" ]; then
  echo "WARN: hash mismatch — once upgrade ile verified .so deploy etmeden Explorer verify basarisiz olur."
  echo "  solana program deploy target/deploy/uav_fun.so --program-id $PROGRAM_ID --url $RPC -k $KP"
  echo "Devam etmek icin Enter (veya Ctrl+C)..."
  read -r _
fi

echo "== verify-from-repo (upload PDA) =="
COMMIT="$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || curl -fsSL https://api.github.com/repos/uavdotfun/uavprgm/commits/main | python3 -c 'import sys,json;print(json.load(sys.stdin)["sha"])')"
# Workspace root = repo root (Cargo.lock). Do not set --mount-path programs.
printf 'y\n' | solana-verify verify-from-repo \
  --url "$RPC" \
  --program-id "$PROGRAM_ID" \
  --library-name uav_fun \
  --keypair "$KP" \
  --commit-hash "$COMMIT" \
  "$REPO_URL"

echo "== OtterSec remote job =="
solana-verify remote submit-job --program-id "$PROGRAM_ID" --uploader "$UPLOADER"
echo "Status: https://verify.osec.io/status/$PROGRAM_ID"
echo "Explorer: https://explorer.solana.com/address/$PROGRAM_ID/verified-build"
