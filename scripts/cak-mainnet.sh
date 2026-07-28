#!/usr/bin/env bash
# One-shot mainnet deploy of uav_fun (slim build-wsl binary).
set -euo pipefail
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
KP="$HOME/uavdapp-target/deploy/uav_fun-keypair.json"

export PATH="$HOME/.local/share/solana/install/active_release/bin:$HOME/.cargo/bin:$HOME/.avm/bin:$PATH"

echo "== build-wsl (slim) =="
bash "$SRC/scripts/build-wsl.sh"
cp -f "$SRC/target/deploy/uav_fun-keypair.json" "$KP"
chmod 600 "$KP"

mkdir -p "$HOME/.config/solana"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$URL" >/dev/null

echo "Deployer: $(solana address)"
echo "Program:  $(solana-keygen pubkey "$KP")"
BYTES="$(wc -c < "$SO" | tr -d ' ')"
echo "SO bytes: $BYTES"
solana balance --url "$URL"
solana rent "$BYTES" --url "$URL"

echo "==== MAINNET DEPLOY ===="
solana program deploy "$SO" \
  --program-id "$KP" \
  --url "$URL" \
  --max-len "$BYTES" \
  --with-compute-unit-price 1

echo "==== PROGRAM SHOW ===="
solana program show "$PROGRAM_ID" --url "$URL"
echo "DEPLOY_OK $PROGRAM_ID"
