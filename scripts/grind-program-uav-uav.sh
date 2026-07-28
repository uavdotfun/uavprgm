#!/usr/bin/env bash
# Grind a NEW uav_fun program keypair ending with UAV (uppercase).
# Default is ends-with only (~seconds). For UAV…UAV use MODE=both (hours–days).
#
# Usage (WSL):
#   bash programs/scripts/grind-program-uav-uav.sh
#   MODE=both GRIND_THREADS=24 bash programs/scripts/grind-program-uav-uav.sh
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"

SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
OUT_DIR="$SRC/vanity"
mkdir -p "$OUT_DIR"
cd "$OUT_DIR"

THREADS="${GRIND_THREADS:-$(nproc 2>/dev/null || echo 20)}"
MODE="${MODE:-ends}" # ends | both | starts
PREFIX="${VANITY_PREFIX:-UAV}"
SUFFIX="${VANITY_SUFFIX:-UAV}"

echo "=== Grind program id MODE=$MODE ==="
echo "threads=$THREADS"
echo "working dir: $OUT_DIR"
echo "started: $(date -Is)"

case "$MODE" in
  both)
    echo "pattern: ${PREFIX}…${SUFFIX} (avg ~58^6)"
    solana-keygen grind \
      --starts-and-ends-with "${PREFIX}:${SUFFIX}:1" \
      --num-threads "$THREADS" \
      --no-bip39-passphrase
    ;;
  starts)
    echo "pattern: ${PREFIX}… (avg ~58^3)"
    solana-keygen grind \
      --starts-with "${PREFIX}:1" \
      --num-threads "$THREADS" \
      --no-bip39-passphrase
    ;;
  *)
    echo "pattern: …${SUFFIX} (avg ~58^3)"
    solana-keygen grind \
      --ends-with "${SUFFIX}:1" \
      --num-threads "$THREADS" \
      --no-bip39-passphrase
    ;;
esac

HIT="$(ls -t *"${SUFFIX}".json 2>/dev/null | head -1 || true)"
if [ -z "$HIT" ]; then
  HIT="$(ls -t ./*.json 2>/dev/null | head -1 || true)"
fi
if [ -z "$HIT" ]; then
  echo "ERROR: grind finished but no keypair json found in $OUT_DIR"
  exit 1
fi

PUB="$(solana-keygen pubkey "$HIT")"
echo "FOUND: $PUB"
echo "$PUB" > "$OUT_DIR/PROGRAM_ID_UAV.txt"
cp -f "$HIT" "$OUT_DIR/uav_fun-keypair.VANITY.json"

DEPLOY="$SRC/target/deploy"
mkdir -p "$DEPLOY"
if [ -f "$DEPLOY/uav_fun-keypair.json" ]; then
  cp -f "$DEPLOY/uav_fun-keypair.json" "$DEPLOY/uav_fun-keypair.BEFORE-VANITY.json"
fi
cp -f "$HIT" "$DEPLOY/uav_fun-keypair.json"
if [ -d "$HOME/uavdapp-target/deploy" ]; then
  cp -f "$HIT" "$HOME/uavdapp-target/deploy/uav_fun-keypair.json"
fi

echo "Installed → $DEPLOY/uav_fun-keypair.json"
echo "Next: update declare_id!(\"$PUB\") in lib.rs + Anchor.toml + app settings"
echo "GRIND_OK $PUB"
