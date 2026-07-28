#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"

echo "== solana =="
solana --version
rustc --version

if ! command -v cc >/dev/null 2>&1; then
  echo "== installing micromamba compilers (no sudo) =="
  curl -Ls https://micro.mamba.pm/api/micromamba/linux-64/latest | tar -xvj -C /tmp bin/micromamba
  export MAMBA_ROOT_PREFIX="$HOME/micromamba"
  eval "$(/tmp/bin/micromamba shell hook -s bash)"
  micromamba create -y -n uavdev -c conda-forge \
    compilers pkg-config openssl libudev clang cxx-compiler protobuf make cmake
  micromamba activate uavdev
fi

echo "== cc =="
command -v cc
cc --version | head -1

# Anchor via AVM
if ! command -v anchor >/dev/null 2>&1; then
  echo "== installing AVM + Anchor 0.30.1 =="
  cargo install --git https://github.com/coral-xyz/anchor --tag v0.30.1 avm --locked --force
  export PATH="$HOME/.cargo/bin:$PATH"
  avm install 0.30.1
  avm use 0.30.1
fi

anchor --version
echo TOOLCHAIN_OK
