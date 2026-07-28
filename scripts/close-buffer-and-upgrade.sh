#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
cp -f "$SRC/target/deploy/treasury-keypair.json" "$HOME/.config/solana/id.json"
solana program close 2vANKQyLvvtrQ8RUfxdAAwCT8V35NvdFCXCw1R4yKHDi --url devnet --bypass-warning 2>/dev/null || true
echo "Balance: $(solana balance --url devnet)"
bash "$SRC/scripts/devnet-upgrade.sh"
