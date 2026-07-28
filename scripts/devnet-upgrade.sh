#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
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

echo "Deployer: $(solana address)"
echo "Balance: $(solana balance)"
BYTES=$(wc -c < "$SO" | tr -d ' ')
echo "SO bytes=$BYTES"

# Reclaim any stale buffers
for buf in 5M9CfQLHCQn84noRvZ2cyVzS66zb28oR3fzHcA4asw9n J5T6FFjpyo3GhUdMJtaQgELpqPQghB6CLWGdWezmz9CJ 8TYLM2osVfh7SVJrAZf2B631rEhFZYyGKqo6eW6gKKrz 3c9WwaXdedrwA9RceeJyYPh8JzB9mUEJsYwbMUyXDDCG 2vANKQyLvvtrQ8RUfxdAAwCT8V35NvdFCXCw1R4yKHDi; do
  solana program close "$buf" --url "$HOST" --bypass-warning 2>/dev/null || true
done
echo "Balance after buffer reclaim: $(solana balance)"

solana program deploy "$SO" \
  --program-id "$KP" \
  --url "$HOST" \
  --with-compute-unit-price 5000 \
  --max-sign-attempts 30

echo "==== upgraded program ===="
solana program show "$PROGRAM_ID" --url "$HOST"
echo "DEPLOY_DEVNET_OK"
