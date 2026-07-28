#!/usr/bin/env bash
set -euo pipefail
export PATH=/home/alika/.local/share/solana/install/active_release/bin:/home/alika/.cargo/bin:/usr/bin:/bin
WIN="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp"
cd "$WIN"

echo "=== PRE ==="
solana config get
echo "bal=$(solana balance)"
OLD="$(cat programs/target/deploy/CURRENT_PROGRAM_ID.txt | sed 's/NEW_PROGRAM_ID=//' | tr -d '\r\n')"
echo "OLD=$OLD"
solana program show "$OLD" || true

BUILD=/home/alika/uavdapp-build
mkdir -p "$BUILD/programs/uav_fun"
rsync -a --delete --exclude target --exclude .git \
  "$WIN/programs/programs/uav_fun/" "$BUILD/programs/uav_fun/"

echo "=== CLOSE + REDEPLOY ==="
export OLD_PROGRAM_ID="$OLD"
bash programs/scripts/cycle-close-and-redeploy.sh

echo "=== DONE ==="
cat programs/target/deploy/CURRENT_PROGRAM_ID.txt
solana balance
