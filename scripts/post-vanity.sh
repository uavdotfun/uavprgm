#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"

cp -f "/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/target/deploy/treasury-keypair.json" /mnt/c/Users/alika/uav-treasury-keypair.json
cp -f "/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/metadata/security.json" /mnt/c/Users/alika/uav-security.json

APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
PROGRAM_ID=P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV
URL="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"

cd /mnt/c/Users/alika
cmd.exe /c "npx --yes @solana-program/program-metadata@latest write security ${PROGRAM_ID} C:\\Users\\alika\\uav-security.json -k C:\\Users\\alika\\uav-treasury-keypair.json --rpc ${URL}"

echo "META_OK"

# Mainnet balance check + deploy if funded
bash "/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/scripts/deploy.sh" mainnet-beta
