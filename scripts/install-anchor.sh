#!/usr/bin/env bash
set -euo pipefail
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
eval "$(/tmp/mm/bin/micromamba shell hook -s bash)"
micromamba activate uavdev
export PATH="$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CC="$(which gcc)"
export CXX="$(which g++)"

echo "cc=$CC"
which cargo solana

if ! command -v avm >/dev/null 2>&1; then
  echo "== cargo install avm =="
  cargo install --git https://github.com/coral-xyz/anchor --tag v0.30.1 avm --locked --force
fi
export PATH="$HOME/.cargo/bin:$PATH"
avm install 0.30.1 || true
avm use 0.30.1
anchor --version
echo ANCHOR_OK
