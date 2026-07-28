#!/usr/bin/env bash
set -euo pipefail
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
ADDR="$(/home/alika/.local/share/solana/install/active_release/bin/solana address -k /mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs/target/deploy/treasury-keypair.json)"

python3 - <<PY
import json, urllib.request
addr = "$ADDR"
rpc = "$HOST"

def rpc_call(method, params):
    body = json.dumps({"jsonrpc":"2.0","id":1,"method":method,"params":params}).encode()
    req = urllib.request.Request(rpc, data=body, headers={"Content-Type":"application/json"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.loads(r.read())["result"]

all_sigs = []
before = None
for _ in range(3):
    opts = {"limit": 50}
    if before:
        opts["before"] = before
    batch = rpc_call("getSignaturesForAddress", [addr, opts])
    if not batch:
        break
    all_sigs.extend(batch)
    before = batch[-1]["signature"]

print(f"=== Büyük SOL hareketleri (|Δ| > 0.01 SOL) — {len(all_sigs)} tx tarandı ===\n")
rows = []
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
    if abs(delta) <= 0.01:
        continue
    logs = meta.get("logMessages") or []
    ix = "?"
    for L in logs:
        if "uav.fun::" in L:
            ix = L.split("uav.fun::")[-1].strip(); break
        if "Instruction:" in L:
            ix = L.split("Instruction:")[-1].strip()
    if ix == "?":
        if any("BPFLoaderUpgradeab1e" in L for L in logs):
            ix = "PROGRAM deploy/upgrade/buffer"
        elif any("Write" in L for L in logs):
            ix = "buffer write"
    rows.append((ent.get("blockTime"), delta, meta["fee"]/1e9, ix, sig[:20]+"..."))

rows.sort(key=lambda r: r[0] or 0, reverse=True)
for t, d, f, ix, s in rows:
    import datetime
    ts = datetime.datetime.utcfromtimestamp(t).strftime('%Y-%m-%d %H:%M') if t else '?'
    print(f"{ts}  Δ={d:+.4f} SOL  fee={f:.6f}  {ix}  {s}")

# running balance estimate from deltas
net = sum(r[1] for r in rows)
print(f"\nBüyük hareketlerin net toplamı: {net:+.4f} SOL")
PY
