/**
 * uav.fun Solana Program
 * ======================
 *
 * ## Mimari
 * Tek program: `uav_fun`. UAV = PDA; vault = PDA; Partnership = PDA.
 * Authority = treasury.
 *
 * Program id (vanity …UAV): `P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV`
 *
 * ## Build / Deploy (WSL)
 * ```bash
 * # 1) Treasury’ye SOL yükle (deploy ~2.6 SOL + fee)
 * #    Adres: HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
 * #    Devnet: https://faucet.solana.com
 * #    Mainnet: gerçek SOL gönder
 *
 * # 2) Windows’ta keypair JSON (bir kez):
 * #    node -e "..."  → programs/target/deploy/treasury-keypair.json
 *
 * wsl
 * bash programs/scripts/build.sh
 * bash programs/scripts/deploy.sh              # both
 * bash programs/scripts/deploy.sh devnet       # sadece test
 * bash programs/scripts/upload-metadata.sh devnet
 * bash programs/scripts/upload-metadata.sh mainnet-beta
 * ```
 *
 * ## Explorer’da uav.fun + logo
 * Program Metadata (`programs/metadata/security.json`) — admin’den de push edilir:
 * - Mainnet: https://explorer.solana.com/address/P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV
 * - Devnet:  https://explorer.solana.com/address/P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV?cluster=devnet
 * Site: https://uav.fun · Dapp: https://dapp.uav.fun · Logo: admin Settings’ten rewritable
 *
 * ## Admin ağ switch + brand
 * Admin → Settings → Solana network (Mainnet / Devnet).
 * Brand URLs / logo → Push Explorer metadata (devnet + mainnet).
 * Dapp header: LIVE · Mainnet|Devnet (Explorer link).
 */

# uav.fun Program

Program id: `P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV`

```bash
bash programs/scripts/build.sh
bash programs/scripts/deploy.sh
```
