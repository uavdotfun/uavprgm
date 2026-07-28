#!/usr/bin/env bash
set -euo pipefail
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
export PATH="$HOME/micromamba/envs/uavdev/bin:$HOME/.avm/bin:$HOME/.cache/solana/v1.54/platform-tools/rust/bin:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CC="$(command -v gcc)"
export CXX="$(command -v g++)"
export RUSTC="$HOME/.cache/solana/v1.54/platform-tools/rust/bin/rustc"
export CARGO="$HOME/.cache/solana/v1.54/platform-tools/rust/bin/cargo"
export CARGO_TARGET_DIR="$HOME/uavdapp-target"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
cd "$SRC"
rm -f rust-toolchain.toml
avm use 0.32.1 || true
echo "gcc=$CC"
"$RUSTC" --version
command -v cargo-build-sbf
echo "== cargo-build-sbf =="
cargo-build-sbf --manifest-path programs/uav_fun/Cargo.toml --no-rustup-override --optimize-size
echo "BUILD_OK"
ls -la "$CARGO_TARGET_DIR/deploy/"
# sync artifacts
mkdir -p "$SRC/target/deploy"
cp -f "$CARGO_TARGET_DIR/deploy/uav_fun.so" "$SRC/target/deploy/"
if [ -f "$SRC/target/deploy/uav_fun-keypair.json" ]; then
  cp -f "$SRC/target/deploy/uav_fun-keypair.json" "$CARGO_TARGET_DIR/deploy/uav_fun-keypair.json"
fi
BYTES=$(wc -c < "$CARGO_TARGET_DIR/deploy/uav_fun.so" | tr -d ' ')
echo "BYTES=$BYTES"
