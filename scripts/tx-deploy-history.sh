#!/usr/bin/env bash
set -euo pipefail
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
ADDR="$(/home/alika/.local/share/solana/install/active_release/bin/solana address -k /mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/target/deploy/treasury-keypair.json)"

python3 - <<'PY'
import json, urllib.request, datetime
addr = open('/dev/stdin').read().strip() if False else """$ADDR"""
rpc = """$HOST"""

def rpc_call(method, params):
    body = json.dumps({"jsonrpc":"2.0","id":1,"method":method,"params":params}).encode()
    req = urllib.request.Request(rpc, data=body, headers={"Content-Type":"application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.loads(r.read())["result"]

addr = "$ADDR"
rpc = "$HOST"
all_sigs = []
before = None
for _ in range(6):
    opts = {"limit": 50}
    if before:
        opts["before"] = before
    batch = rpc_call("getSignaturesForAddress", [addr, opts])
    if not batch:
        break
    all_sigs.extend(batch)
    before = batch[-1]["signature"]

deploy_out = []
deploy_in = []
for ent in all_sigs:
    sig = ent["signature"]
    tx = rpc_call("getTransaction", [sig, {"encoding":"json","maxSupportedTransactionVersion":0}])
    if not tx or not tx.get("meta"):
        continue
    meta = tx["meta"]
    keys = tx["transaction"]["message"]["accountKeys"]
    idx = next((i for i,k in enumerate(keys) if k == addr), None)
    if idx is None:
        continue
    delta = (meta["postBalances"][idx] - meta["preBalances"][idx]) / 1e9
    logs = "\n".join(meta.get("logMessages") or [])
    if "BPFLoaderUpgradeab1e" not in logs:
        continue
    t = ent.get("blockTime")
    ts = datetime.datetime.fromtimestamp(t, datetime.UTC).strftime('%Y-%m-%d %H:%M') if t else '?'
    if delta < -1:
        deploy_out.append((ts, delta, sig[:24]))
    elif delta > 1:
        deploy_in.append((ts, delta, sig[:24]))

print("=== Program deploy/upgrade — cüzdandan çıkan (>1 SOL) ===")
for row in deploy_out:
    print(f"  {row[0]}  {row[1]:+.4f} SOL  {row[2]}...")
if not deploy_out:
    print("  (son 300 tx içinde yok — ilk deploy daha eski olabilir)")

print("\n=== Buffer/program close — cüzdana dönen (>1 SOL) ===")
for row in deploy_in:
    print(f"  {row[0]}  {row[1]:+.4f} SOL  {row[2]}...")
PY
