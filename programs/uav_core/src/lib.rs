use anchor_lang::prelude::*;

pub mod errors;
pub mod instructions;
pub mod state;

use instructions::*;

declare_id!("uAv7gDizpQruGphs3NiWP7CmjsQWn2S4PW9FxCUMuAv");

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

    /// Buy one partnership slot: SOL → UAV vault PDA. Mints/assigns partnership NFT to buyer.
    pub fn buy_partnership(ctx: Context<BuyPartnership>, slots: u8) -> Result<()> {
        instructions::buy_partnership::handler(ctx, slots)
    }

    /// Claim accrued rewards from vault / reward vault when claim_open.
    pub fn claim_rewards(
        ctx: Context<ClaimRewards>,
        sol_lamports: u64,
        uav_amount: u64,
        note: String,
    ) -> Result<()> {
        instructions::claim_rewards::handler(ctx, sol_lamports, uav_amount, note)
    }

    /// Instant sell within window — burns/returns NFT, pays seller from vault with loss %.
    pub fn instant_sell(ctx: Context<InstantSell>) -> Result<()> {
        instructions::instant_sell::handler(ctx)
    }

    /// User requests force-exit (locks partnership on-chain as pending_exit).
    pub fn request_force_exit(ctx: Context<RequestForceExit>) -> Result<()> {
        instructions::request_force_exit::handler(ctx)
    }

    /// Admin resolves force-exit: accept (pay + close) or reject (restore).
    pub fn resolve_force_exit(
        ctx: Context<ResolveForceExit>,
        accept: bool,
        offer_lamports: u64,
    ) -> Result<()> {
        instructions::resolve_force_exit::handler(ctx, accept, offer_lamports)
    }

    /// Admin distributes vault SOL to split recipients (configured off-chain / stored %).
    pub fn distribute_split(ctx: Context<DistributeSplit>, amount_lamports: u64) -> Result<()> {
        instructions::distribute_split::handler(ctx, amount_lamports)
    }

    /// Anchor a certificate id + verify hash on-chain (memo-like event + account).
    pub fn record_certificate(
        ctx: Context<RecordCertificate>,
        cert_id: String,
        cert_hash: [u8; 32],
    ) -> Result<()> {
        instructions::record_certificate::handler(ctx, cert_id, cert_hash)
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
        metadata_uri: String,
    ) -> Result<()> {
        instructions::mint_partnership_nft::handler(ctx, metadata_uri)
    }

    /// Admin + current owner: move NFT custody (registry owner updated).
    pub fn admin_transfer_nft(ctx: Context<AdminTransferNft>) -> Result<()> {
        instructions::admin_nft::handler_transfer(ctx)
    }

    /// Admin + current owner: move NFT + partnership rights to new wallet.
    pub fn admin_reassign_partnership(ctx: Context<AdminReassignPartnership>) -> Result<()> {
        instructions::admin_nft::handler_reassign(ctx)
    }

    /// Admin lock / unlock NFT (blocks peer transfer + listing).
    pub fn admin_lock_nft(ctx: Context<AdminLockNft>, locked: bool) -> Result<()> {
        instructions::admin_nft::handler_lock(ctx, locked)
    }

    /// Peer transfer when transferable=true (migrates partnership rights).
    pub fn transfer_partnership_nft(ctx: Context<TransferPartnershipNft>) -> Result<()> {
        instructions::transfer_partnership_nft::handler(ctx)
    }

    /// List NFT into program escrow (marketplace must be enabled).
    pub fn list_nft(ctx: Context<ListNft>, price_lamports: u64) -> Result<()> {
        instructions::marketplace_nft::handler_list(ctx, price_lamports)
    }

    /// Cancel listing — return NFT from escrow to seller.
    pub fn cancel_listing(ctx: Context<CancelListing>) -> Result<()> {
        instructions::marketplace_nft::handler_cancel(ctx)
    }

    /// Set minimum $UAV balance (raw units) required for buy_partnership. 0 = off.
    pub fn set_holder_policy(ctx: Context<SetHolderPolicy>, min_uav_raw: u64) -> Result<()> {
        instructions::set_holder_policy::handler(ctx, min_uav_raw)
    }

    /// Buy listed NFT — royalty to vault, remainder to seller; NFT + partnership to buyer.
    pub fn buy_listed_nft(ctx: Context<BuyListedNft>) -> Result<()> {
        instructions::marketplace_nft::handler_buy(ctx)
    }

    /// Create timed auction (NFT → escrow). Marketplace must be enabled.
    pub fn create_auction(
        ctx: Context<CreateAuction>,
        min_bid_lamports: u64,
        duration_secs: i64,
    ) -> Result<()> {
        instructions::auction_nft::handler_create(ctx, min_bid_lamports, duration_secs)
    }

    /// Place bid on active auction (refunds previous highest bidder).
    pub fn place_bid(ctx: Context<PlaceBid>, amount: u64) -> Result<()> {
        instructions::auction_nft::handler_bid(ctx, amount)
    }

    /// Settle ended auction — pay seller + royalty, transfer NFT/rights to winner (or return to seller).
    pub fn settle_auction(ctx: Context<SettleAuction>) -> Result<()> {
        instructions::auction_nft::handler_settle(ctx)
    }

    /// Cancel auction with no bids — return NFT to seller.
    pub fn cancel_auction(ctx: Context<CancelAuction>) -> Result<()> {
        instructions::auction_nft::handler_cancel(ctx)
    }
}
