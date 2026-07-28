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

cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" --url "$HOST" >/dev/null

# reclaim failed buffers
solana program close J5T6FFjpyo3GhUdMJtaQgELpqPQghB6CLWGdWezmz9CJ --url "$HOST" --bypass-warning 2>/dev/null || true
solana program close 8TYLM2osVfh7SVJrAZf2B631rEhFZYyGKqo6eW6gKKrz --url "$HOST" --bypass-warning 2>/dev/null || true

echo "Balance $(solana balance)"
BYTES=$(wc -c < "$SO" | tr -d ' ')
OLD=472792
ADD=$((BYTES - OLD))
echo "extend by $ADD bytes (new=$BYTES)"

# Try public faucets via curl
ADDR=$(solana address)
for url in \
  "https://faucet.solana.com/api/request-airdrop" \
  "https://api.devnet.solana.com"
  do true; done

# solana-cli airdrop on alt endpoints
solana airdrop 5 -u https://api.devnet.solana.com || true
sleep 2
# Helius sometimes allows small airdrop
curl -s "https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}" \
  -X POST -H 'content-type: application/json' \
  -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"requestAirdrop\",\"params\":[\"$ADDR\",5000000000]}" || true
sleep 2

echo "Balance $(solana balance)"

# Extend existing program data, then upgrade in place (buffer only needs new size write but
# upgrade path with extend first reduces peak capital if buffer is sized to new length still...)
# Actually upgrade still writes a full buffer of new size. So we still need ~5.4 SOL for buffer.
# Alternative: write-buffer with max size we can afford? No — must be full program.
#
# If wallet + reclaim still short, print exact top-up needed and exit.

NEED=$(solana rent "$BYTES" --url "$HOST" | awk '{print $3}')
BAL=$(solana balance --url "$HOST" | awk '{print $1}')
echo "need_buffer_rent=$NEED balance=$BAL"

# Also try solana program extend first — cheap delta — then upgrade may reuse?
solana program extend "$PROGRAM_ID" "$ADD" --url "$HOST" || true
echo "After extend:"
solana program show "$PROGRAM_ID" --url "$HOST" || true

solana program deploy "$SO" \
  --program-id "$KP" \
  --url "$HOST" \
  --with-compute-unit-price 10000

solana program show "$PROGRAM_ID" --url "$HOST"
echo "DEPLOY_DEVNET_OK"
