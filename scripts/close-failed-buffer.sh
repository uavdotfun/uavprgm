#!/usr/bin/env bash
set -euo pipefail
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
URL="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$URL" >/dev/null
echo "Closing failed buffer..."
solana program close ZPQEPcaWpvTUgCZyCRAaN9JF3fyJDt7HbKtECtTLpsN --url "$URL" --bypass-warning || true
solana balance --url "$URL"
