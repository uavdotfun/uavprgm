#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$HOME/uavdapp-target"
cd /mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/programs/uav_fun
if ! command -v cargo-bloat >/dev/null 2>&1; then
  cargo install cargo-bloat --quiet
fi
echo "=== Top crates ==="
cargo bloat --release -n 20 --crates 2>/dev/null | tail -25
echo ""
echo "=== Top functions (uav_fun) ==="
cargo bloat --release -n 25 --package uav_fun 2>/dev/null | tail -30
