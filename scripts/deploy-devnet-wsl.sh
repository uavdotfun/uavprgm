#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/micromamba/envs/uavdev/bin:$HOME/.avm/bin:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
KP="$HOME/uavdapp-target/deploy/uav_fun-keypair.json"

# Prefer vanity keypair from Windows tree
if [ -f "$SRC/target/deploy/uav_fun-keypair.json" ]; then
  cp -f "$SRC/target/deploy/uav_fun-keypair.json" "$KP"
fi

mkdir -p "$HOME/.config/solana"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"

HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$HOST" >/dev/null
echo "Deployer: $(solana address)"
echo "Balance: $(solana balance)"

solana airdrop 2 -u https://api.devnet.solana.com || true
sleep 2
solana airdrop 2 -u https://api.devnet.solana.com || true
echo "Balance after airdrop: $(solana balance -u https://api.devnet.solana.com)"

BYTES=$(wc -c < "$SO" | tr -d ' ')
RENT=$(solana rent "$BYTES" --url "$HOST" | awk '{print $3}')
echo "Program bytes=$BYTES rent≈$RENT SOL"

# Mainnet estimate (same bytes)
MAIN_HOST="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
MAIN_RENT=$(solana rent "$BYTES" --url "$MAIN_HOST" | awk '{print $3}')
echo "MAINNET_RENT_SOL=$MAIN_RENT"
echo "MAINNET_NEED_SOL=$(awk -v r="$MAIN_RENT" 'BEGIN{printf "%.4f", r+0.05}')"

solana program deploy "$SO" \
  --program-id "$KP" \
  --url "$HOST" \
  --max-len "$BYTES" \
  --with-compute-unit-price 5000

echo "==== program show ===="
solana program show "$PROGRAM_ID" --url "$HOST"
echo "DEPLOY_DEVNET_OK"
