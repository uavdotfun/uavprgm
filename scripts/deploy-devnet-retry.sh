#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/micromamba/envs/uavdev/bin:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
KP="$SRC/target/deploy/uav_fun-keypair.json"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"

mkdir -p "$HOME/.config/solana"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$HOST" >/dev/null

echo "Deployer $(solana address)"
echo "Balance $(solana balance)"

# Recover failed buffer if present
solana program close 8TYLM2osVfh7SVJrAZf2B631rEhFZYyGKqo6eW6gKKrz --url "$HOST" --bypass-warning 2>/dev/null || true

# Airdrop spam (public RPC + alternatives)
for i in 1 2 3 4 5 6; do
  solana airdrop 2 -u https://api.devnet.solana.com || true
  sleep 3
done

echo "Balance now: $(solana balance --url "$HOST")"
BYTES=$(wc -c < "$SO" | tr -d ' ')
echo "New SO bytes=$BYTES"
solana program show "$PROGRAM_ID" --url "$HOST" || true

# Prefer upgrade path (program already exists) — extend + upgrade
solana program deploy "$SO" \
  --program-id "$KP" \
  --url "$HOST" \
  --upgrade-authority "$HOME/.config/solana/id.json" \
  --with-compute-unit-price 5000 \
  || solana program deploy "$SO" \
    --program-id "$KP" \
    --url "$HOST" \
    --max-len "$BYTES" \
    --with-compute-unit-price 5000

echo "==== show ===="
solana program show "$PROGRAM_ID" --url "$HOST"
echo "MAINNET_RENT=$(solana rent "$BYTES" --url "https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}" | awk '{print $3}')"
echo "DEPLOY_DEVNET_OK"
