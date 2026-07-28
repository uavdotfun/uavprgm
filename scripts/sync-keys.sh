#!/usr/bin/env bash
set -euo pipefail
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
eval "$(/tmp/mm/bin/micromamba shell hook -s bash)"
micromamba activate uavdev
PT_BIN="$HOME/.cache/solana/v1.54/platform-tools/rust/bin"
export PATH="$HOME/.avm/bin:$PT_BIN:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CARGO_TARGET_DIR="$HOME/uavdapp-target"
avm use 0.32.1

SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
cd "$SRC"
mkdir -p target/deploy
cp -f "$HOME/uavdapp-target/deploy/uav_fun-keypair.json" target/deploy/
cp -f "$HOME/uavdapp-target/deploy/uav_fun.so" target/deploy/

PUBKEY=$(solana-keygen pubkey target/deploy/uav_fun-keypair.json)
echo "Program pubkey: $PUBKEY"

anchor keys sync

echo "--- after sync ---"
grep -n "declare_id\|uav_fun" programs/uav_fun/src/lib.rs Anchor.toml | head -40

# Rebuild with real program id so .so matches declare_id
bash scripts/build.sh
