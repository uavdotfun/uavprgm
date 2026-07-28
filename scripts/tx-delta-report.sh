#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
ADDR="$(solana address -k /mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/target/deploy/treasury-keypair.json)"

python3 - <<PY
import json, urllib.request
addr = "$ADDR"
rpc = "$HOST"

def rpc_call(method, params):
    body = json.dumps({"jsonrpc":"2.0","id":1,"method":method,"params":params}).encode()
    req = urllib.request.Request(rpc, data=body, headers={"Content-Type":"application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read())["result"]

sigs = rpc_call("getSignaturesForAddress", [addr, {"limit": 25}])
print("=== Son 25 işlem — SOL delta (treasury cüzdanı) ===\n")
print(f"{'Δ SOL':>12}  {'fee':>10}  instruction / not")
print("-" * 70)
total_out = 0
for ent in sigs:
    sig = ent["signature"]
    tx = rpc_call("getTransaction", [sig, {"encoding":"json","maxSupportedTransactionVersion":0}])
    if not tx or not tx.get("meta"):
        continue
    meta = tx["meta"]
    msg = tx["transaction"]["message"]
    keys = msg["accountKeys"]
    # find treasury index
    idx = next((i for i,k in enumerate(keys) if k == addr), None)
    if idx is None:
        continue
    pre = meta["preBalances"][idx]
    post = meta["postBalances"][idx]
    delta = (post - pre) / 1e9
    fee = meta["fee"] / 1e9
    if delta < -0.001:
        total_out += -delta
    # detect program logs
    logs = meta.get("logMessages") or []
    ix = ""
    for L in logs:
        if "Instruction:" in L and "uav.fun" not in L:
            ix = L.split("Instruction:")[-1].strip()
            break
        if "uav.fun::" in L:
            ix = L.split("uav.fun::")[-1].strip()
    if not ix:
        for L in logs:
            if "Upgrade" in L or "deploy" in L.lower() or "Buffer" in L:
                ix = L[:60]
                break
        if not ix and any("BPFLoaderUpgradeab1e" in L for L in logs):
            ix = "PROGRAM UPGRADE/DEPLOY"
        if not ix:
            ix = (logs[0][:50] + "...") if logs else "?"
    print(f"{delta:12.6f}  {fee:10.6f}  {ix}")

print(f"\nToplam cüzdandan çıkan (Δ<0, son 25 tx): ~{total_out:.4f} SOL")
PY
