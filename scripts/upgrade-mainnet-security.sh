#!/usr/bin/env bash
# Upgrade mainnet uav_fun (security_txt) + refresh program metadata logo.
set -euo pipefail
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app"
APP_ENV="$APP/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
KP="$HOME/uavdapp-target/deploy/uav_fun-keypair.json"

export PATH="$HOME/.local/share/solana/install/active_release/bin:$HOME/.cargo/bin:$HOME/.avm/bin:$PATH"

echo "== rebuild with security_txt =="
bash "$SRC/scripts/build-wsl.sh"
cp -f "$SRC/target/deploy/uav_fun-keypair.json" "$KP"
chmod 600 "$KP"

mkdir -p "$HOME/.config/solana"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$URL" >/dev/null

NEW_BYTES="$(wc -c < "$SO" | tr -d ' ')"
CUR_BYTES="$(solana program show "$PROGRAM_ID" --url "$URL" | awk '/Data Length/ {print $3}')"
echo "on-chain=$CUR_BYTES new=$NEW_BYTES"
if [ "$NEW_BYTES" -gt "$CUR_BYTES" ]; then
  EXTRA=$((NEW_BYTES - CUR_BYTES + 1024))
  echo "==== EXTEND +$EXTRA ===="
  solana program extend "$PROGRAM_ID" "$EXTRA" --url "$URL"
fi

echo "==== UPGRADE ===="
solana program deploy "$SO" \
  --program-id "$KP" \
  --url "$URL" \
  --with-compute-unit-price 1

echo "==== METADATA LOGO ===="
bash "$SRC/scripts/upload-metadata.sh" mainnet-beta "$PROGRAM_ID"

solana program show "$PROGRAM_ID" --url "$URL"
echo "UPGRADE_OK"
