#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
ADDR=HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
echo "BAL=$(solana balance "$ADDR" --url "$HOST")"
solana program show P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV --url "$HOST" || true
ls -la "$HOME/uavdapp-target/deploy/uav_fun.so" 2>/dev/null || true
