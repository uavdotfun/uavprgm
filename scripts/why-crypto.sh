#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
cd "/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
cargo +1.85.0 tree -i crypto-common@0.2.2 2>&1 | head -40
echo '---'
cargo +1.85.0 tree -i crypto-common@0.1.7 2>&1 | head -40
