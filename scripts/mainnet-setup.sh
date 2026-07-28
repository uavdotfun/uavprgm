#!/usr/bin/env bash
# Mainnet post-deploy: initialize protocol + push security metadata (cheap).
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app"
APP_ENV="$APP/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"

cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$URL" >/dev/null

echo "==== Program status ===="
solana program show "$PROGRAM_ID" --url "$URL"

echo "==== Push security metadata (admin-rewritable later via Settings) ===="
bash "$SRC/scripts/upload-metadata.sh" mainnet-beta "$PROGRAM_ID" || true

echo "==== Done ===="
echo "In Admin → Settings: set cluster to Mainnet, then Push Explorer metadata."
echo "First UAV create will initialize protocol PDA automatically."
