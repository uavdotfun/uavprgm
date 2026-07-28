#!/usr/bin/env bash
set -euo pipefail
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
KP="$HOME/uavdapp-target/deploy/uav_fun-keypair.json"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$URL" >/dev/null
solana balance --url "$URL"
echo "==== EXTEND 10240 ===="
solana program extend "$PROGRAM_ID" 10240 --url "$URL"
echo "==== UPGRADE ===="
solana program deploy "$SO" --program-id "$KP" --url "$URL" --with-compute-unit-price 1
bash "$SRC/scripts/upload-metadata.sh" mainnet-beta "$PROGRAM_ID"
solana program show "$PROGRAM_ID" --url "$URL"
echo DONE
