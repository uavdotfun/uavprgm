#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
cp -f "$SRC/target/deploy/treasury-keypair.json" "$HOME/.config/solana/id.json"
solana program close DkutXXNEd4SxpBJ59MKWhfFyYioQBAt11NuFxq4xEaDk --url devnet --bypass-warning || true
solana balance --url devnet
