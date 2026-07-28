#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
cp -f "$SRC/target/deploy/treasury-keypair.json" "$HOME/.config/solana/id.json"
solana config set --url "$HOST" --keypair "$HOME/.config/solana/id.json" >/dev/null
solana program close 5M9CfQLHCQn84noRvZ2cyVzS66zb28oR3fzHcA4asw9n --url "$HOST" --bypass-warning || true
echo "BAL=$(solana balance)"
ADDR=$(solana address)
curl -sS -X POST https://api.devnet.solana.com \
  -H 'Content-Type: application/json' \
  -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"requestAirdrop\",\"params\":[\"$ADDR\",2000000000]}"
echo
# Multiple small airdrops over time via public RPC
for i in 1 2 3 4 5; do
  solana airdrop 1 -u https://api.testnet.solana.com 2>/dev/null || true
  solana airdrop 1 -u https://api.devnet.solana.com 2>/dev/null || true
  sleep 5
done
echo "BAL2=$(solana balance)"
# If still short, show exact top-up
python3 - <<'PY'
import subprocess
bal=float(subprocess.check_output("solana balance --url https://api.devnet.solana.com",shell=True).split()[0])
need=5.40
print(f"wallet={bal:.6f} need_buffer≈{need:.2f} shortfall≈{max(0,need-bal):.4f}")
PY
