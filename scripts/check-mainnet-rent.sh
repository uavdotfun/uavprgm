#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$URL" >/dev/null
echo "ADDR=$(solana address)"
echo "BAL=$(solana balance --url "$URL")"
SO="${CARGO_TARGET_DIR:-$HOME/uavdapp-target}/deploy/uav_fun.so"
BYTES=$(wc -c < "$SO" | tr -d ' ')
echo "SO_BYTES=$BYTES"
solana rent "$BYTES"
solana program deploy --help 2>&1 | grep -A3 '\-\-max-len' || true
