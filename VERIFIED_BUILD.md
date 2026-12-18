# Verified builds (Solana Explorer)

Explorer **icon / name** come from on-chain [Program Metadata](https://github.com/solana-program/program-metadata) (`security.json` → `write security`). That is separate from **Verified Build**.

## 1) Icon (done via metadata)

```bash
# from WSL
bash programs/scripts/upload-metadata.sh mainnet-beta 8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv
```

`programs/metadata/security.json` → `logo` must be a **square** HTTPS PNG (we use `uav-program-icon.png`).

## 2) GitHub public source (required for Verified Build)

Publish the **Anchor program** (at least `programs/programs/uav_fun` + `Anchor.toml` + `Cargo.lock`) to a public repo, e.g.:

`https://github.com/uavdotfun/uavprgm`

Then set `source_code` in `security.json` to that URL and re-run upload-metadata.

## 3) OtterSec / solana-verify (“Verified Build” onayı)

Kaynak: https://github.com/solana-foundation/solana-verifiable-build  
Docs: https://solana.com/docs/programs/verified-builds

**Önemli:** Explorer’daki yeşil verify, programı “manuel onaylamak” değil. Docker ile deterministik `.so` üretilir → (gerekirse) o `.so` deploy edilir → upgrade authority zincire verify PDA yazar → OtterSec remote job hash’leri karşılaştırır.

### A) Yerel (Docker Desktop + WSL)

```bash
bash programs/scripts/verify-mainnet.sh
```

### B) GitHub Actions

Repo: https://github.com/uavdotfun/uavprgm → Actions → `verified-build`

Tam zincir upload için repo secrets:
- `SOLANA_KEYPAIR` = upgrade authority JSON (treasury)
- `SOLANA_RPC` = Helius/mainnet RPC

Secret yoksa sadece deterministik `.so` artifact üretilir; onayı yine yerel script veya secret ekleyip yeniden çalıştırma ile yapılır.

```bash
cargo install solana-verify --locked

solana-verify build --library-name uav_fun \
  --base-image solanafoundation/solana-verifiable-build:3.1.14

# hash mismatch ise önce verified .so deploy et
solana-verify verify-from-repo -um \
  --program-id 8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv \
  --library-name uav_fun --mount-path programs \
  https://github.com/uavdotfun/uavprgm

solana-verify remote submit-job \
  --program-id 8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv \
  --uploader HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
```

Status: https://verify.osec.io/status/8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv  
Explorer: https://explorer.solana.com/address/8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv/verified-build
