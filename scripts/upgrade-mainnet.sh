#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$HOME/.cargo/bin:/usr/bin:/bin"
WIN="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp"
BUILD="$HOME/uavdapp-build"
KP="$WIN/programs/target/deploy/uav_fun-keypair.json"
AUTH_KP="$HOME/.config/solana/id.json"
NEW_ID="$(solana-keygen pubkey "$KP")"

rsync -a --delete --exclude target --exclude .git \
  "$WIN/programs/programs/uav_fun/" "$BUILD/programs/uav_fun/"
cd "$BUILD"
cargo-build-sbf --manifest-path programs/uav_fun/Cargo.toml
SO="$BUILD/target/deploy/uav_fun.so"
cp -f "$SO" "$WIN/programs/target/deploy/uav_fun.so"
BYTES=$(wc -c < "$SO" | tr -d ' ')
echo "bytes=$BYTES id=$NEW_ID bal=$(solana balance)"

# Upgrade (program exists) — needs temp buffer ~rent; we have ~0.6 SOL liquid, need ~4.12
# So use close+redeploy is NOT an option again. Must UPGRADE with buffer.
# Check balance first
BAL=$(solana balance | awk '{print $1}')
python3 - <<PY
bal=float("$BAL")
need=4.13
print(f"bal={bal} need~{need}")
if bal < need:
    raise SystemExit(f"INSUFFICIENT_FOR_UPGRADE bal={bal}")
PY

solana program deploy "$SO" \
  --program-id "$KP" \
  --keypair "$AUTH_KP" \
  --upgrade-authority "$AUTH_KP" \
  --max-len "$BYTES" \
  --with-compute-unit-price 1000

solana program show "$NEW_ID"
echo "Auth bal after: $(solana balance)"
