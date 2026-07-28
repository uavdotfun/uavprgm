#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
APP_ENV="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/app/server/.env"
HELIUS_KEY="$(grep -E '^HELIUS_API_KEY=' "$APP_ENV" | cut -d= -f2- | tr -d '\r')"
HOST="https://devnet.helius-rpc.com/?api-key=${HELIUS_KEY}"
PROGRAM_ID="P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV"
ADDR="$(solana address -k "$SRC/target/deploy/treasury-keypair.json")"
SO="$HOME/uavdapp-target/deploy/uav_fun.so"
[ -f "$SO" ] || SO="$SRC/target/deploy/uav_fun.so"
BYTES=$(wc -c < "$SO" | tr -d ' ')

python3 - <<'PY'
# Solana rent constants (approx devnet/mainnet same formula)
LAMPORTS_PER_BYTE_YEAR = 6960
BYTES_PER_SOL = 1_000_000_000

def rent_exempt(data_len: int, extra: int = 0) -> float:
    # account header ~128 bytes included in some formulas; anchor uses data only + discriminator
    lamports = (data_len + extra) * LAMPORTS_PER_BYTE_YEAR
    return lamports / BYTES_PER_SOL

# On-chain PDA sizes from state.rs
accounts = {
    "Protocol": 8 + 32 + 4 + 32 + 1 + 1,  # approx
    "UavAccount": 8 + 32 + 4 + 32 + 4 + 32 + 8 + 2 + 4 + 200 + 1 + 8 + 8 + 1,
    "Partnership": 8 + 32 + 32 + 8 + 8 + 1 + 1 + 1,
    "UavNftConfig": 8 + 32 + 32 + 1 + 1 + 1 + 1 + 8 + 8 + 1 + 2 + 32,
    "PartnershipNft (registry)": 8 + 32 + 32 + 32 + 32 + 8 + 1 + 1 + 1 + 4 + 200 + 1,
    "NftListing": 8 + 32 + 32 + 32 + 8 + 8 + 1,
    "NftAuction": 8 + 32 + 32 + 32 + 8 + 8 + 8 + 8 + 32 + 1,
    "WalletGate": 8 + 32 + 1 + 1 + 1,
    "HolderPolicy": 8 + 32 + 8 + 1,
    "CertificateRecord": 8 + 32 + 32 + 4 + 100 + 8 + 1,
}

# Metaplex / SPL one-time rents (typical)
metaplex = {
    "SPL Mint": 82,
    "Token ATA": 165,
    "Metadata (pNFT)": 679,
    "Master Edition": 282,
    "Token Record (pNFT)": 319,
    "Collection metadata+edition+ATA (init_uav_nft_config)": 679 + 282 + 165,
}

print("=== TAHMİNİ RENT (yeni hesap açan instruction başına) ===\n")
print("--- uav_fun PDA rent (tek sefer, kapatılmazsa kilitli kalır) ---")
for k, v in accounts.items():
    print(f"  {k:32} ~{rent_exempt(v):.5f} SOL")

print("\n--- Metaplex / SPL (NFT işlemleri) ---")
for k, v in metaplex.items():
    print(f"  {k:32} ~{rent_exempt(v):.5f} SOL")

print("\n--- Instruction maliyet özeti (ilk kullanım, payer öder) ---")
ix_costs = [
    ("initialize", accounts["Protocol"], "Protocol PDA"),
    ("create_uav", accounts["UavAccount"] + 8 + 32, "Uav + Vault PDA"),
    ("buy_partnership", accounts["Partnership"], "Partnership PDA (partner başına)"),
    ("init_uav_nft_config", accounts["UavNftConfig"] + metaplex["Collection metadata+edition+ATA (init_uav_nft_config)"] + 82, "nft_cfg + collection mint/meta/edition/ATA"),
    ("mint_partnership_nft", accounts["PartnershipNft (registry)"] + 82 + 165 + 679 + 282 + 319, "registry + mint + ATA + meta + edition + token record"),
    ("list_nft", accounts["NftListing"] + 165, "listing PDA + escrow ATA (yoksa)"),
    ("buy_listed_nft", accounts["Partnership"], "alıcı partnership PDA (yoksa) + buyer ATA"),
    ("claim_rewards", 0, "çoğunlukla transfer fee (~0.000005 SOL)"),
    ("set_nft_policy", 0, "sadece tx fee"),
]
for name, extra_bytes, note in ix_costs:
    sol = rent_exempt(extra_bytes) if extra_bytes else 0.000005
    print(f"  {name:24} ~{sol:.5f} SOL   ({note})")

print("\n--- PROGRAM DEPLOY / UPGRADE (treasury'den düşer) ---")
import os
bytes = int(os.environ.get("PROG_BYTES", "1042472"))
onchain = 1053040
for label, blen in [("Mevcut .so", bytes), ("On-chain ProgramData", onchain)]:
    r = rent_exempt(blen, 45)
    print(f"  {label:24} {blen:,} byte → ~{r:.4f} SOL (program hesabında kilitli)")

buf = rent_exempt(bytes, 37)
print(f"  Upgrade buffer (geçici)   {bytes:,} byte → ~{buf:.4f} SOL")
print(f"  Başarılı upgrade: buffer kapanır, SOL geri döner (net ~tx fee)")
print(f"  Başarısız upgrade: buffer açık kalırsa ~{buf:.4f} SOL kilitlenir → program close ile geri al")
print(f"  Upgrade için cüzdanda buffer+fee lazım: ~{buf + 0.02:.2f} SOL likit")
PY

export PROG_BYTES="$BYTES"

echo ""
echo "=== Likit vs kilitli SOL (treasury authority) ==="
WALLET_BAL=$(solana balance "$ADDR" --url "$HOST" | awk '{print $1}')
PROG_DATA=$(solana program show "$PROGRAM_ID" --url "$HOST" | awk '/Balance:/ {print $2}')
echo "Cüzdan (harcayabilir):     $WALLET_BAL SOL"
echo "ProgramData (kilitli rent): $PROG_DATA SOL"
python3 - <<PY
w=float("$WALLET_BAL"); p=float("$PROG_DATA"); print(f"Toplam treasury ekosistemi: {w+p:.4f} SOL")
PY

echo ""
echo "=== Son 8 işlem — fee ve SOL değişimi ==="
SIGS=$(solana transaction-history "$ADDR" --url "$HOST" --limit 8 2>/dev/null | grep -E '^[1-9A-HJ-NP-Za-km-z]{80,90}$' || true)
for sig in $SIGS; do
  echo "--- $sig ---"
  solana confirm -v "$sig" --url "$HOST" 2>/dev/null | grep -E 'Status|Transaction fee|preBalances|postBalances|Instruction:|Program uAv7|Program log:' | head -20 || echo "(parse skip)"
done

echo ""
echo "=== Büyük buffer arama (failed deploy) ==="
for b in BqC1fhpon8LV1mPK11nr1DqHjFJ9tcy9MhmHAAQ1aRDp; do
  solana account "$b" --url "$HOST" 2>&1 | head -5 || true
done
