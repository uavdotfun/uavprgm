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

`https://github.com/uavdotfun/uav-fun-program`

Then set `source_code` in `security.json` to that URL and re-run upload-metadata.

## 3) OtterSec / solana-verify

Docs: https://solana.com/docs/programs/verified-builds

```bash
cargo install solana-verify --locked

# deterministic build (Docker required)
solana-verify build

# upload verification PDA (upgrade authority signs)
solana-verify verify-from-repo \
  -um \
  --program-id 8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv \
  https://github.com/uavdotfun/uav-fun-program \
  --library-name uav_fun \
  --mount-path programs

# queue OtterSec remote job
solana-verify remote submit-job \
  --program-id 8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv \
  --uploader HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
```

Status: https://verify.osec.io/  
Explorer page: https://explorer.solana.com/address/8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv/verified-build
