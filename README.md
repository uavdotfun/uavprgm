# uav.fun program (`uav_fun`)

On-chain Solana Anchor program for [uav.fun](https://uav.fun) — UAV partnership vaults, claims, partnership NFTs (pNFT), and exits.

**Program ID (mainnet):** `8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv`

| Link | URL |
|------|-----|
| dApp | https://dapp.uav.fun |
| Explorer (custom) | https://explorer.uav.fun |
| Solana Explorer | https://explorer.solana.com/address/8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv |
| Verified builds | https://solana.com/docs/programs/verified-builds |

## Layout

```
programs/uav_fun/     Anchor program source
metadata/             Program Metadata (security.json) + IDL snapshot
scripts/              Deploy / metadata helpers
sdk/                  Shared PDA helpers
Anchor.toml
Cargo.toml / Cargo.lock
```

## Build

Requires Solana + Anchor toolchain (see `Anchor.toml`).

```bash
anchor build
# or
cargo-build-sbf
```

## Verified build (OtterSec)

See [VERIFIED_BUILD.md](./VERIFIED_BUILD.md).

```bash
cargo install solana-verify --locked
solana-verify build
solana-verify verify-from-repo -um \
  --program-id 8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv \
  https://github.com/uavdotfun/uavprgm \
  --library-name uav_fun \
  --mount-path programs
```

## License

Source published for transparency / verified builds. Product and brand © uav.fun.
