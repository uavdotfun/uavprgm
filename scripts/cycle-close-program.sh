#!/usr/bin/env bash
# Cycle: withdraw vaults → close program → reclaim ProgramData SOL
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:/usr/bin:/bin"

OLD_ID="${1:-12qfjTjVJD7s4Vz5PufUp3jwLN9m7CiuBMA31UTsgUAV}"
AUTH="$(solana address)"
echo "=== PRE ==="
echo "auth=$AUTH bal=$(solana balance)"
solana program show "$OLD_ID" || true

echo "=== CLOSE $OLD_ID ==="
solana program close "$OLD_ID" \
  --bypass-warning \
  --recipient "$AUTH" \
  --keypair "$HOME/.config/solana/id.json"

echo "=== POST ==="
echo "auth bal=$(solana balance)"
solana program show "$OLD_ID" 2>&1 || true
