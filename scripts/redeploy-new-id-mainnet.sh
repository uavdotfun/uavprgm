#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$HOME/.cargo/bin:/usr/bin:/bin"

WIN="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp"
BUILD="$HOME/uavdapp-build"
SO_OUT="$BUILD/artifacts/uav_fun.so"
KP="$WIN/programs/target/deploy/uav_fun-keypair.json"
AUTH_KP="$HOME/.config/solana/id.json"
NEW_ID="$(solana-keygen pubkey "$KP")"

echo "=== SYNC SOURCE ==="
# Refresh build tree from Windows (program only), keep target/
rsync -a --delete \
  --exclude target \
  --exclude .git \
  "$WIN/programs/programs/uav_fun/" "$BUILD/programs/uav_fun/"
# Also sync workspace Cargo.toml / Anchor if present
cp -f "$WIN/programs/Cargo.toml" "$BUILD/Cargo.toml" 2>/dev/null || true
cp -f "$WIN/programs/Anchor.toml" "$BUILD/Anchor.toml" 2>/dev/null || true
# Ensure declare_id matches
grep -n "declare_id!" "$BUILD/programs/uav_fun/src/lib.rs"

echo "=== BUILD ==="
cd "$BUILD"
# Remove colliding crates if present
rm -rf programs/uav_core programs/uav_assets
cargo-build-sbf --manifest-path programs/uav_fun/Cargo.toml
mkdir -p "$BUILD/artifacts" "$WIN/programs/target/deploy"
cp -f "$BUILD/target/deploy/uav_fun.so" "$SO_OUT"
cp -f "$BUILD/target/deploy/uav_fun.so" "$WIN/programs/target/deploy/uav_fun.so"
BYTES=$(wc -c < "$SO_OUT" | tr -d ' ')
echo "SO bytes=$BYTES id=$NEW_ID"
echo "Auth bal before: $(solana balance)"

echo "=== DEPLOY ==="
solana program deploy "$SO_OUT" \
  --program-id "$KP" \
  --keypair "$AUTH_KP" \
  --upgrade-authority "$AUTH_KP" \
  --max-len "$BYTES" \
  --with-compute-unit-price 1000

echo "=== VERIFY ==="
solana program show "$NEW_ID"
echo "Auth bal after: $(solana balance)"
echo "DEPLOY_OK $NEW_ID"
