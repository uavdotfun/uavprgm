#!/usr/bin/env bash
set -euo pipefail
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
if [ -x /tmp/mm/bin/micromamba ]; then
  eval "$(/tmp/mm/bin/micromamba shell hook -s bash)"
  micromamba activate uavdev || true
fi
export PATH="$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CC="$(which gcc || true)"
export CXX="$(which g++ || true)"
echo "CC=$CC"
cargo install devnet-pow --locked
ADDR=HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
devnet-pow mine -d 3 --reward 0.05 --no-infer -t 2000000000 --pubkey "$ADDR" || \
  devnet-pow mine -d 2 --reward 0.02 -t 1000000000
solana balance "$ADDR" -u https://api.devnet.solana.com
