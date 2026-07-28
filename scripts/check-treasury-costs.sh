#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
[ -f "$SO" ] || SO="$SRC/target/deploy/uav_fun.so"

ADDR="$(solana address -k "$TREASURY_KP")"
echo "=== Treasury ==="
echo "Address: $ADDR"
BAL="$(solana balance "$ADDR" --url "$HOST")"
echo "Balance: $BAL"

echo ""
echo "=== Program binary ==="
BYTES=$(wc -c < "$SO" | tr -d ' ')
echo "uav_fun.so bytes: $BYTES"
# rent-exempt for program data ~= bytes * 2 (program + buffer during deploy)
RENT_EST=$(python3 - <<PY
bytes=$BYTES
# Solana program deploy: buffer account rent + program account rent upgrade
# Rough: lamports per byte-year; deploy cost ~ (program_len * 6960) lamports per KB tier
# Official rule of thumb: rent for program account = (data_len + 45) * 6960 for upgradeable
import math
data_len = bytes
lamports_per_byte_year = 6960
# upgradeable program: max(program_len, 2*program_len) during buffer write
buffer_rent = (data_len + 37) * lamports_per_byte_year  # buffer header
program_rent = (data_len + 45) * lamports_per_byte_year
deploy_one_shot = buffer_rent + program_rent  # worst case new deploy
upgrade_extra = buffer_rent  # upgrade writes to buffer then copies
print(f"buffer_rent_est_sol={buffer_rent/1e9:.4f}")
print(f"program_rent_total_sol={program_rent/1e9:.4f}")
print(f"upgrade_attempt_sol={upgrade_extra/1e9:.4f}")
print(f"full_deploy_sol={deploy_one_shot/1e9:.4f}")
PY
)
echo "$RENT_EST"

echo ""
echo "=== Open buffers (locked SOL) ==="
solana program show --buffers --url "$HOST" 2>&1 || true

echo ""
echo "=== Deployed program ==="
solana program show "$PROGRAM_ID" --url "$HOST" 2>&1 || true

echo ""
echo "=== Recent signatures (last 15) ==="
solana transaction-history "$ADDR" --url "$HOST" --limit 15 2>&1 || true
