#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
KP="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/target/deploy/treasury-keypair.json"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env" | cut -d= -f2- | tr -d '\r')"
echo "Treasury: $(solana-keygen pubkey "$KP")"
echo -n "DEVNET:  "; solana balance -k "$KP" -u "https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}" || solana balance -k "$KP" -u https://api.devnet.solana.com
echo -n "MAINNET: "; solana balance -k "$KP" -u "https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
