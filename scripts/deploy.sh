#!/usr/bin/env bash
# Deploy uav_fun to devnet and/or mainnet via Helius RPC.
# Usage:
#   bash scripts/deploy.sh              # both
#   bash scripts/deploy.sh devnet
#   bash scripts/deploy.sh mainnet-beta
set -euo pipefail

CLUSTER_ARG="${1:-both}"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
TREASURY_KP="$SRC/target/deploy/treasury-keypair.json"

export MAMBA_ROOT_PREFIX="$HOME/micromamba"
if [ -x /tmp/mm/bin/micromamba ]; then
  eval "$(/tmp/mm/bin/micromamba shell hook -s bash)"
  micromamba activate uavdev || true
fi

PT_BIN="$HOME/.cache/solana/v1.54/platform-tools/rust/bin"
export PATH="$HOME/.avm/bin:$PT_BIN:$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"
export CARGO_TARGET_DIR="$HOME/uavdapp-target"
export CC="$(which gcc 2>/dev/null || true)"
export CXX="$(which g++ 2>/dev/null || true)"

if [ ! -f "$TREASURY_KP" ]; then
  echo "Missing $TREASURY_KP — generate from Windows first (treasury keypair)."
  exit 1
fi

mkdir -p "$HOME/.config/solana"
cp -f "$TREASURY_KP" "$HOME/.config/solana/id.json"
chmod 600 "$HOME/.config/solana/id.json"
solana config set --keypair "$HOME/.config/solana/id.json" >/dev/null
echo "Deployer: $(solana address)"

bash "$SRC/scripts/build.sh"

SO="$HOME/uavdapp-target/deploy/uav_fun.so"
KP="$HOME/uavdapp-target/deploy/uav_fun-keypair.json"
mkdir -p "$SRC/target/deploy"
cp -f "$SO" "$SRC/target/deploy/" 2>/dev/null || true
cp -f "$KP" "$SRC/target/deploy/" 2>/dev/null || true

deploy_one() {
  local cluster="$1"
  local host
  case "$cluster" in
    devnet) host="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}" ;;
    mainnet-beta|mainnet) host="https://mainnet.helius-rpc.com/?api-key=${HELIUS_KEY}"; cluster="mainnet-beta" ;;
    *) echo "Unknown cluster $cluster"; return 1 ;;
  esac

  echo "==== Deploy $cluster ===="
  solana config set --url "$host" >/dev/null
  local bal
  bal="$(solana balance 2>/dev/null | awk '{print $1}')"
  echo "Balance: ${bal:-?} SOL"

  if [ "$cluster" = "devnet" ]; then
    # Prefer public RPC for airdrop (Helius often rate-limits)
    solana airdrop 2 -u https://api.devnet.solana.com || true
    sleep 2
    solana airdrop 2 -u https://api.devnet.solana.com || true
    bal="$(solana balance -u https://api.devnet.solana.com 2>/dev/null | awk '{print $1}')"
    echo "Balance after airdrop attempt: ${bal:-?} SOL"
  fi

  bal="$(solana balance --url "$host" 2>/dev/null | awk '{print $1}')"
  local so_bytes
  so_bytes="$(wc -c < "$SO" | tr -d ' ')"
  local rent_need
  rent_need="$(solana rent "$so_bytes" --url "$host" 2>/dev/null | awk '{print $3}')"
  # exact-size deploy (no 2x growth buffer) + tiny priority fee on mainnet
  local min_need
  min_need="$(awk -v r="${rent_need:-3.3}" 'BEGIN { printf "%.6f", r + 0.04 }')"
  echo "Program bytes: $so_bytes · rent ≈ ${rent_need:-?} SOL · need ≥ ${min_need} SOL (fees)"

  awk -v b="${bal:-0}" -v n="$min_need" 'BEGIN { exit !(b+0 >= n+0) }' || {
    echo "INSUFFICIENT FUNDS for $cluster deploy."
    echo "  Balance: ${bal:-0} SOL"
    echo "  Need:    ≥ ${min_need} SOL (rent ${rent_need} + ~0.04 fee)"
    echo "  Top up:  ~$(awk -v b="${bal:-0}" -v n="$min_need" 'BEGIN { printf "%.4f", n-b }') SOL → HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my"
    return 2
  }

  local cu_price=1
  if [ "$cluster" = "devnet" ]; then
    cu_price=5000
  fi

  # Cheapest durable deploy: max-len = exact .so size (upgrade later grows with extra SOL)
  solana program deploy "$SO" \
    --program-id "$KP" \
    --url "$host" \
    --max-len "$so_bytes" \
    --with-compute-unit-price "$cu_price" \
    || solana program deploy "$SO" \
      --program-id "$KP" \
      --url "$host" \
      --max-len "$so_bytes"

  echo "Program $PROGRAM_ID on $cluster:"
  solana program show "$PROGRAM_ID" --url "$host" || true
}

case "$CLUSTER_ARG" in
  both)
    deploy_one devnet
    deploy_one mainnet-beta
    ;;
  *)
    deploy_one "$CLUSTER_ARG"
    ;;
esac

echo "DONE. Program ID: $PROGRAM_ID"
