#!/usr/bin/env bash
# Full cycle after close: grind → patch IDs → build → deploy → print NEW_ID
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$HOME/.cargo/bin:/usr/bin:/bin"

WIN="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp"
BUILD="$HOME/uavdapp-build"
DEP="$WIN/programs/target/deploy"
OLD_ID="${OLD_PROGRAM_ID:-12qfjTjVJD7s4Vz5PufUp3jwLN9m7CiuBMA31UTsgUAV}"

echo "=== GRIND NEW …UAV KEYPAIR ==="
cd /tmp
rm -f ./*UAV.json 2>/dev/null || true
solana-keygen grind --ends-with UAV:1 --num-threads 8
FOUND=$(ls -1 ./*UAV.json | head -1)
NEW_ID=$(solana-keygen pubkey "$FOUND")
echo "NEW_ID=$NEW_ID"
mkdir -p "$DEP"
cp -f "$FOUND" "$DEP/uav_fun-keypair.NEW.json"
cp -f "$FOUND" "$DEP/uav_fun-keypair.json"
# backup closed
echo "$OLD_ID" > "$DEP/LAST_CLOSED_PROGRAM_ID.txt"

echo "=== PATCH DECLARE_ID / CONFIGS ==="
# Patch via python for reliability on Windows paths
python3 - <<PY
from pathlib import Path
old = "$OLD_ID"
new = "$NEW_ID"
root = Path("$WIN")
patterns = [
    "programs/programs/uav_fun/src/lib.rs",
    "programs/Anchor.toml",
    "programs/sdk/pdas.js",
    "programs/metadata/idl.json",
    "app/server/src/config.js",
    "app/server/src/services/programClient.js",
    "app/server/src/services/store.js",
    "app/src/api/program.js",
    "app/src/config/env.js",
    "app/explorer/src/lib/rpc.js",
    "app/server/.env",
    "app/.env",
    "app/explorer/.env",
    "app/server/scripts/mainnet-e2e-simulate-user-flow.js",
    "app/server/scripts/mainnet-bootstrap-new-program.js",
    "app/server/scripts/mainnet-init-nft-config.js",
    "app/server/scripts/mainnet-test-first-nft.js",
    "app/server/scripts/mainnet-mint-first-resume.js",
    "app/server/scripts/write-first-nft-meta.js",
    "app/server/scripts/cycle-withdraw-before-close.js",
    "app/server/scripts/launch-fresh-reset.js",
]
n = 0
for rel in patterns:
    p = root / rel
    if not p.exists():
        print("skip missing", rel)
        continue
    txt = p.read_text(encoding="utf-8")
    if old not in txt:
        print("no-old", rel)
        continue
    p.write_text(txt.replace(old, new), encoding="utf-8")
    n += 1
    print("patched", rel)
print(f"patched_files={n}")
print(new)
PY

echo "=== SYNC + BUILD ==="
rsync -a --delete --exclude target --exclude .git \
  "$WIN/programs/programs/uav_fun/" "$BUILD/programs/uav_fun/"
cp -f "$WIN/programs/Cargo.toml" "$BUILD/Cargo.toml" 2>/dev/null || true
cp -f "$WIN/programs/Anchor.toml" "$BUILD/Anchor.toml" 2>/dev/null || true
grep declare_id "$BUILD/programs/uav_fun/src/lib.rs"
cd "$BUILD"
rm -rf programs/uav_core programs/uav_assets
cargo-build-sbf --manifest-path programs/uav_fun/Cargo.toml
mkdir -p "$BUILD/artifacts"
cp -f "$BUILD/target/deploy/uav_fun.so" "$BUILD/artifacts/uav_fun.so"
cp -f "$BUILD/target/deploy/uav_fun.so" "$DEP/uav_fun.so"
BYTES=$(wc -c < "$BUILD/artifacts/uav_fun.so" | tr -d ' ')
echo "SO bytes=$BYTES"

echo "=== DEPLOY ==="
echo "bal=$(solana balance)"
solana program deploy "$BUILD/artifacts/uav_fun.so" \
  --program-id "$DEP/uav_fun-keypair.json" \
  --keypair "$HOME/.config/solana/id.json" \
  --upgrade-authority "$HOME/.config/solana/id.json" \
  --max-len "$BYTES" \
  --with-compute-unit-price 1000

solana program show "$NEW_ID"
echo "bal_after=$(solana balance)"
echo "NEW_PROGRAM_ID=$NEW_ID" | tee "$DEP/CURRENT_PROGRAM_ID.txt"
echo "CYCLE_DEPLOY_OK $NEW_ID"
