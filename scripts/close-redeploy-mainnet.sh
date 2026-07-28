#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:/usr/bin:/bin"

WIN="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
SO_SRC="/home/alika/uavdapp-build/artifacts/uav_fun.so"
SO_FALLBACK="$WIN/target/deploy/uav_fun.so"
KP="$WIN/target/deploy/uav_fun-keypair.json"
AUTH_KP="$HOME/.config/solana/id.json"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
AUTH="HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my"

if [ -f "$SO_SRC" ]; then SO="$SO_SRC"; else SO="$SO_FALLBACK"; fi

echo "=== PRECHECK ==="
echo "RPC: $(solana config get | awk -F': ' '/RPC URL/{print $2}')"
echo "Fee payer: $(solana address)"
echo "SO: $SO ($(wc -c < "$SO" | tr -d ' ') bytes)"
echo "KP pubkey: $(solana-keygen pubkey "$KP")"
test "$(solana-keygen pubkey "$KP")" = "$PROGRAM_ID"
test "$(solana address)" = "$AUTH"
echo "Auth bal: $(solana balance)"
echo "ProgramData bal: $(solana balance Gbku6gBBX3gs2U2Vzu2DcWjipHoSs6fpckmxiz96ToWh || true)"
solana program show "$PROGRAM_ID" || true

BYTES=$(wc -c < "$SO" | tr -d ' ')
echo "Deploy max-len will be: $BYTES"

echo ""
echo "=== CLOSE ==="
solana program close "$PROGRAM_ID" \
  --bypass-warning \
  --recipient "$AUTH" \
  --keypair "$AUTH_KP"

echo "Auth bal after close: $(solana balance)"
echo "Program show after close (expect fail/closed):"
solana program show "$PROGRAM_ID" 2>&1 || true

echo ""
echo "=== REDEPLOY ==="
# Use exact size to minimize rent; authority = fee payer (treasury)
solana program deploy "$SO" \
  --program-id "$KP" \
  --keypair "$AUTH_KP" \
  --upgrade-authority "$AUTH_KP" \
  --max-len "$BYTES" \
  --with-compute-unit-price 1000

echo ""
echo "=== VERIFY ==="
solana program show "$PROGRAM_ID"
echo "Auth bal final: $(solana balance)"
echo "DONE"
