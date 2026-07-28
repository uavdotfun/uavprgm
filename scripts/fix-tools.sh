#!/usr/bin/env bash
set -euo pipefail
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
eval "$(/tmp/mm/bin/micromamba shell hook -s bash)"
micromamba activate uavdev
export PATH="$HOME/.avm/bin:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CC="$(which gcc)"
export CXX="$(which g++)"

echo "== force install platform-tools =="
cargo-build-sbf --force-tools-install --install-only 2>&1 | tail -30

# Find platform-tools cargo version
PT=$(find "$HOME/.cache/solana" -type f -name cargo -path "*platform-tools*" 2>/dev/null | head -5)
echo "cargo paths: $PT"
for c in $PT; do
  echo "== $c =="
  "$c" --version || true
done

# Also check rustc in platform tools
find "$HOME/.cache/solana" -type f -name rustc -path "*platform-tools*" 2>/dev/null | head -3 | while read r; do
  echo "== $r =="; "$r" --version || true
done
