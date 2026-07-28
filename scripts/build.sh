#!/usr/bin/env bash
set -euo pipefail
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
# Prefer env activate without requiring /tmp/mm micromamba binary
if [ -d "$HOME/micromamba/envs/uavdev/bin" ]; then
  export PATH="$HOME/micromamba/envs/uavdev/bin:$PATH"
elif [ -x /tmp/mm/bin/micromamba ]; then
  eval "$(/tmp/mm/bin/micromamba shell hook -s bash)"
  micromamba activate uavdev || true
elif [ -x "$HOME/bin/micromamba" ]; then
  eval "$("$HOME/bin/micromamba" shell hook -s bash)"
  micromamba activate uavdev || true
fi

PT_BIN="$HOME/.cache/solana/v1.54/platform-tools/rust/bin"
export PATH="$HOME/.avm/bin:$PT_BIN:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CC="$(which gcc)"
export CXX="$(which g++)"
export RUSTC="$PT_BIN/rustc"
export CARGO="$PT_BIN/cargo"

# OneDrive/WSL mount cannot write .so via llvm-objcopy — build on Linux FS
export CARGO_TARGET_DIR="$HOME/uavdapp-target"
mkdir -p "$CARGO_TARGET_DIR"

avm use 0.32.1
rustc --version
cargo --version

SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
cd "$SRC"
rm -f rust-toolchain.toml

echo "== cargo-build-sbf =="
cargo-build-sbf --manifest-path programs/uav_fun/Cargo.toml --no-rustup-override 2>&1
echo BUILD_EXIT:$?

echo "== artifacts =="
ls -la "$CARGO_TARGET_DIR/deploy/" 2>/dev/null || ls -la "$CARGO_TARGET_DIR/sbpf-solana-solana/release/" 2>/dev/null || find "$CARGO_TARGET_DIR" -name 'uav_fun.so' 2>/dev/null

# Copy deploy artifacts back for Anchor/IDL tooling (best-effort)
mkdir -p "$SRC/target/deploy"
if [ -f "$CARGO_TARGET_DIR/deploy/uav_fun.so" ]; then
  cp -f "$CARGO_TARGET_DIR/deploy/uav_fun.so" "$SRC/target/deploy/" || true
  # Prefer Windows vanity keypair if present (do not let cargo overwrite it)
  if [ -f "$SRC/target/deploy/uav_fun-keypair.json" ]; then
    cp -f "$SRC/target/deploy/uav_fun-keypair.json" "$CARGO_TARGET_DIR/deploy/uav_fun-keypair.json" || true
  elif [ -f "$CARGO_TARGET_DIR/deploy/uav_fun-keypair.json" ]; then
    cp -f "$CARGO_TARGET_DIR/deploy/uav_fun-keypair.json" "$SRC/target/deploy/" 2>/dev/null || true
  fi
  echo "Copied .so to programs/target/deploy/"
  echo "Program pubkey: $(solana-keygen pubkey "$CARGO_TARGET_DIR/deploy/uav_fun-keypair.json" 2>/dev/null || true)"
fi
