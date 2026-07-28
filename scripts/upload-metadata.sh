#!/usr/bin/env bash
# Push Program Metadata (Explorer name + square icon) for current vanity program.
set -euo pipefail
CLUSTER="${1:-mainnet-beta}"
PROGRAM_ID="${2:-Asd35gGYhH5Zr2d9xVxeLCmtdk5wE36b3rfQX8ysUAV}"
SAFE_DIR="/mnt/c/Users/alika"
PROJ="$(find /mnt/c/Users/alika/OneDrive -maxdepth 2 -type d -name uavdapp 2>/dev/null | head -1)"
if [ -z "$PROJ" ]; then echo "uavdapp not found"; exit 1; fi
META_SRC="$PROJ/programs/metadata/security.json"
IDL_SRC="$PROJ/programs/metadata/idl.json"
KP_SRC="$PROJ/programs/target/deploy/treasury-keypair.json"
APP_ENV="$PROJ/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
cp -f "$META_SRC" "$SAFE_DIR/uav-security.json"
cp -f "$IDL_SRC" "$SAFE_DIR/uav-idl.json" 2>/dev/null || true
cp -f "$KP_SRC" "$SAFE_DIR/uav-treasury-keypair.json"
case "$CLUSTER" in
  devnet) URL="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}" ;;
  mainnet-beta|mainnet) URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"; CLUSTER="mainnet-beta" ;;
  *) echo "usage: $0 [devnet|mainnet-beta] [program_id]"; exit 1 ;;
esac
echo "Writing security metadata for $PROGRAM_ID on $CLUSTER"
echo "logo=$(python3 -c "import json;print(json.load(open('$SAFE_DIR/uav-security.json'))['logo'])" 2>/dev/null || true)"
cd "$SAFE_DIR"
cmd.exe /c "npx --yes @solana-program/program-metadata@latest write security ${PROGRAM_ID} C:\\Users\\alika\\uav-security.json -k C:\\Users\\alika\\uav-treasury-keypair.json --rpc ${URL}"
echo "Writing IDL metadata for $PROGRAM_ID on $CLUSTER"
cmd.exe /c "npx --yes @solana-program/program-metadata@latest write idl ${PROGRAM_ID} C:\\Users\\alika\\uav-idl.json -k C:\\Users\\alika\\uav-treasury-keypair.json --rpc ${URL}" || echo "IDL write skipped/failed (non-fatal)"
echo "Explorer: https://explorer.solana.com/address/${PROGRAM_ID}"
echo "Verified builds need a PUBLIC GitHub repo of programs/ + solana-verify (see programs/VERIFIED_BUILD.md)"
