use anchor_lang::prelude::*;

pub mod errors;
pub mod instructions;
#[macro_use]
mod log;
pub mod state;

use instructions::*;

declare_id!("8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv");

#[cfg(not(feature = "no-entrypoint"))]
use solana_security_txt::security_txt;

#[cfg(not(feature = "no-entrypoint"))]
security_txt! {
    name: "uav.fun",
    project_url: "https://uav.fun",
    contacts: "email:dapp@uav.fun,link:https://x.com/uavdotfun",
    policy: "https://dapp.uav.fun/privacy.html",
    preferred_languages: "en",
    source_code: "https://uav.fun"
}

/// uav.fun on-chain protocol
///
/// One program for the whole platform. Each UAV is a PDA account under this program.
/// Authority (treasury / admin multisig) configures UAVs, claim windows, NFT policy,
/// split routes. Users buy partnerships, hold partnership NFTs, claim only when the
/// program says claim is open — backend policy is enforced on-chain.
#[program]
pub mod uav_fun {
    use super::*;

    /// Bootstrap protocol config. `authority` should be the treasury / admin key.
    pub fn initialize(ctx: Context<Initialize>, protocol_name: String) -> Result<()> {
        instructions::initialize::handler(ctx, protocol_name)
    }

    /// Register a new UAV mission (PDA). Creates vault + optional NFT collection mint.
    pub fn create_uav(
        ctx: Context<CreateUav>,
        uav_id: String,
        name: String,
        price_lamports: u64,
        max_slots: u16,
        metadata_uri: String,
    ) -> Result<()> {
        instructions::create_uav::handler(ctx, uav_id, name, price_lamports, max_slots, metadata_uri)
    }

    /// Update UAV listing (price, max, metadata URI, claim config flags).
    pub fn update_uav(
        ctx: Context<UpdateUav>,
        price_lamports: Option<u64>,
        max_slots: Option<u16>,
        metadata_uri: Option<String>,
        claim_open: Option<bool>,
        transferable_nft: Option<bool>,
    ) -> Result<()> {
        instructions::update_uav::handler(
            ctx,
            price_lamports,
            max_slots,
            metadata_uri,
            claim_open,
            transferable_nft,
        )
    }

    /// Buy one partnership: SOL → vault. Each buy creates a new indexed partnership (same wallet OK).
    pub fn buy_partnership(
        ctx: Context<BuyPartnership>,
        slots: u8,
        partnership_index: u64,
    ) -> Result<()> {
        instructions::buy_partnership::handler(ctx, slots, partnership_index)
    }

    /// Claim accrued rewards from vault / reward vault when claim_open.
    pub fn claim_rewards(
        ctx: Context<ClaimRewards>,
        partnership_index: u64,
        sol_lamports: u64,
        uav_amount: u64,
        note: String,
    ) -> Result<()> {
        instructions::claim_rewards::handler(ctx, partnership_index, sol_lamports, uav_amount, note)
    }

    /// Instant sell within window — burns/returns NFT, pays seller from vault with loss %.
    pub fn instant_sell(ctx: Context<InstantSell>, partnership_index: u64) -> Result<()> {
        instructions::instant_sell::handler(ctx, partnership_index)
    }

    /// User requests force-exit (locks partnership on-chain as pending_exit).
    pub fn request_force_exit(ctx: Context<RequestForceExit>, partnership_index: u64) -> Result<()> {
        instructions::request_force_exit::handler(ctx, partnership_index)
    }

    /// Admin resolves force-exit: accept (pay + close) or reject (restore).
    pub fn resolve_force_exit(
        ctx: Context<ResolveForceExit>,
        partnership_index: u64,
        accept: bool,
        offer_lamports: u64,
    ) -> Result<()> {
        instructions::resolve_force_exit::handler(ctx, partnership_index, accept, offer_lamports)
    }

    /// Admin distributes vault SOL to split recipients (configured off-chain / stored %).
    pub fn distribute_split(ctx: Context<DistributeSplit>, amount_lamports: u64) -> Result<()> {
        instructions::distribute_split::handler(ctx, amount_lamports)
    }

    /// Anchor a certificate id + verify hash on-chain (memo-like event + account).
    pub fn record_certificate(
        ctx: Context<RecordCertificate>,
        partnership_index: u64,
        cert_id: String,
        cert_hash: [u8; 32],
    ) -> Result<()> {
        instructions::record_certificate::handler(ctx, partnership_index, cert_id, cert_hash)
    }

    /// Pause / unpause protocol (admin).
    pub fn set_paused(ctx: Context<SetPaused>, paused: bool) -> Result<()> {
        instructions::set_paused::handler(ctx, paused)
    }

    /// Set / update platform $UAV reward mint + create program token vault ATA.
    pub fn set_reward_mint(ctx: Context<SetRewardMint>) -> Result<()> {
        instructions::set_reward_mint::handler(ctx)
    }

    /// Transfer protocol authority (e.g. rotate treasury).
    pub fn transfer_authority(ctx: Context<TransferAuthority>) -> Result<()> {
        instructions::transfer_authority::handler(ctx)
    }

    /// Ban / suspend a wallet on-chain (enforced on buy, claim, sell, force-exit).
    pub fn set_wallet_status(
        ctx: Context<SetWalletStatus>,
        uav_banned: bool,
        claim_banned: bool,
        suspended_until: i64,
    ) -> Result<()> {
        instructions::set_wallet_status::handler(ctx, uav_banned, claim_banned, suspended_until)
    }

    /// Set daily reward rates per slot (SOL lamports and/or $UAV raw). Either may be 0.
    pub fn set_uav_daily_rewards(
        ctx: Context<SetUavDailyRewards>,
        daily_sol_lamports: u64,
        daily_uav_raw: u64,
    ) -> Result<()> {
        instructions::set_uav_daily_rewards::handler(ctx, daily_sol_lamports, daily_uav_raw)
    }

    // ── Partnership NFT + marketplace foundation ──────────────────────────

    /// Create per-UAV NFT collection mint + policy config (admin).
    pub fn init_uav_nft_config(ctx: Context<InitUavNftConfig>) -> Result<()> {
        instructions::init_uav_nft_config::handler(ctx)
    }

    /// Toggle transferable / marketplace / admin transfer / royalty (admin).
    pub fn set_nft_policy(
        ctx: Context<SetNftPolicy>,
        transferable: Option<bool>,
        marketplace_enabled: Option<bool>,
        admin_can_transfer: Option<bool>,
        minting_enabled: Option<bool>,
        seller_fee_basis_points: Option<u16>,
    ) -> Result<()> {
        instructions::set_nft_policy::handler(
            ctx,
            transferable,
            marketplace_enabled,
            admin_can_transfer,
            minting_enabled,
            seller_fee_basis_points,
        )
    }

    /// Grow legacy nft_cfg accounts to include seller_fee_basis_points (admin).
    pub fn migrate_nft_config(ctx: Context<MigrateNftConfig>) -> Result<()> {
        instructions::set_nft_policy::handler_migrate(ctx)
    }

    /// Mint partnership NFT to partner ATA (freeze if soulbound). Call after buy.
    pub fn mint_partnership_nft(
        ctx: Context<MintPartnershipNft>,
        partnership_index: u64,
        metadata_uri: String,
    ) -> Result<()> {
        instructions::mint_partnership_nft::handler(ctx, partnership_index, metadata_uri)
    }

    // TODO(mainnet-size): admin_transfer / reassign / lock / peer transfer parked

    // TODO(mainnet-size): marketplace + auction ix parked

    /// Set minimum $UAV balance (raw units) required for buy_partnership. 0 = off.
    pub fn set_holder_policy(ctx: Context<SetHolderPolicy>, min_uav_raw: u64) -> Result<()> {
        instructions::set_holder_policy::handler(ctx, min_uav_raw)
    }

    /// Reclaim partnership NFT into program pool (escrow) — user signs on sell / exit.
    pub fn reclaim_partnership_nft(
        ctx: Context<ReclaimPartnershipNft>,
        partnership_index: u64,
    ) -> Result<()> {
        instructions::nft_pool::handler_reclaim(ctx, partnership_index)
    }

    /// Assign a pooled NFT to an active partner (reuse instead of minting new).
    pub fn assign_pooled_nft(ctx: Context<AssignPooledNft>, partnership_index: u64) -> Result<()> {
        instructions::nft_pool::handler_assign(ctx, partnership_index)
    }

    // ── Staking (append-only; legacy partnership ix unchanged) ─────────────

    /// Admin: create a $UAV stake tier + stake vault ATA + reward vault (SOL + $UAV ATA).
    pub fn create_stake_tier(
        ctx: Context<CreateStakeTier>,
        tier_id: String,
        name: String,
        linked_uav_id: String,
        lock_secs: u32,
        max_total: u64,
        min_stake: u64,
        max_stake_per_position: u64,
        daily_uav_per_m: u64,
        daily_sol_per_m: u64,
        early_unstake_allowed: bool,
        penalty_until_secs: [u32; 4],
        penalty_bps: [u16; 4],
        penalty_band_count: u8,
    ) -> Result<()> {
        instructions::stake::handler_create(
            ctx,
            tier_id,
            name,
            linked_uav_id,
            lock_secs,
            max_total,
            min_stake,
            max_stake_per_position,
            daily_uav_per_m,
            daily_sol_per_m,
            early_unstake_allowed,
            penalty_until_secs,
            penalty_bps,
            penalty_band_count,
        )
    }

    /// Admin: update tier rates, capacity, accepting flag, early-unstake policy, etc.
    pub fn update_stake_tier(
        ctx: Context<UpdateStakeTier>,
        name: Option<String>,
        linked_uav_id: Option<String>,
        lock_secs: Option<u32>,
        max_total: Option<u64>,
        min_stake: Option<u64>,
        max_stake_per_position: Option<u64>,
        daily_uav_per_m: Option<u64>,
        daily_sol_per_m: Option<u64>,
        accepting_stakes: Option<bool>,
        early_unstake_allowed: Option<bool>,
        penalty_until_secs: Option<[u32; 4]>,
        penalty_bps: Option<[u16; 4]>,
        penalty_band_count: Option<u8>,
        active: Option<bool>,
    ) -> Result<()> {
        instructions::stake::handler_update(
            ctx,
            name,
            linked_uav_id,
            lock_secs,
            max_total,
            min_stake,
            max_stake_per_position,
            daily_uav_per_m,
            daily_sol_per_m,
            accepting_stakes,
            early_unstake_allowed,
            penalty_until_secs,
            penalty_bps,
            penalty_band_count,
            active,
        )
    }

    /// Admin: prefund tier reward vault with $UAV and/or SOL.
    pub fn fund_stake_rewards(
        ctx: Context<FundStakeRewards>,
        uav_amount: u64,
        sol_lamports: u64,
    ) -> Result<()> {
        instructions::stake::handler_fund(ctx, uav_amount, sol_lamports)
    }

    /// User: lock `$UAV` into tier stake vault; opens a new indexed position.
    pub fn stake(ctx: Context<Stake>, amount: u64, stake_index: u64) -> Result<()> {
        instructions::stake::handler_stake(ctx, amount, stake_index)
    }

    /// User: claim accrued rewards from tier reward vault ($UAV and/or SOL).
    pub fn claim_stake_rewards(
        ctx: Context<ClaimStakeRewards>,
        stake_index: u64,
        sol_lamports: u64,
        uav_amount: u64,
    ) -> Result<()> {
        instructions::stake::handler_claim_stake(ctx, stake_index, sol_lamports, uav_amount)
    }

    /// User: return principal (minus early penalty → reward vault) and close position.
    pub fn unstake(ctx: Context<Unstake>, stake_index: u64) -> Result<()> {
        instructions::stake::handler_unstake(ctx, stake_index)
    }
}
