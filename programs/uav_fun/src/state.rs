use anchor_lang::prelude::*;

/// Global protocol config — one account, authority = treasury / admin.
#[account]
pub struct Protocol {
    pub authority: Pubkey,
    pub paused: bool,
    pub uav_count: u32,
    pub name: String,
    pub bump: u8,
}

impl Protocol {
    pub const MAX_NAME: usize = 64;
    pub fn space(name_len: usize) -> usize {
        8 + 32 + 1 + 4 + 4 + name_len + 1
    }
}

/// Platform reward mint ($UAV) + bumps for token vault authority PDA.
#[account]
pub struct RewardConfig {
    pub protocol: Pubkey,
    pub mint: Pubkey,
    pub decimals: u8,
    pub bump: u8,
    pub authority_bump: u8,
}

impl RewardConfig {
    pub fn space() -> usize {
        8 + 32 + 32 + 1 + 1 + 1
    }
}

/// Per-UAV on-chain state (PDA seeds: ["uav", protocol, uav_id])
#[account]
pub struct UavAccount {
    pub protocol: Pubkey,
    pub uav_id: String,
    pub name: String,
    pub metadata_uri: String,
    pub price_lamports: u64,
    pub max_slots: u16,
    pub slots_sold: u16,
    pub vault_bump: u8,
    pub bump: u8,
    pub claim_open: bool,
    pub transferable_nft: bool,
    pub instant_sell_loss_bps: u16,
    pub instant_sell_window_secs: u32,
    pub nft_collection: Pubkey,
    pub total_sol_in: u64,
    pub total_sol_out: u64,
    pub active: bool,
}

impl UavAccount {
    pub const MAX_ID: usize = 32;
    pub const MAX_NAME: usize = 64;
    /// Short storage/API URI only — full JSON lives off-chain (saves ~0.0007 SOL rent per UAV).
    pub const MAX_URI: usize = 96;
    pub fn space() -> usize {
        8 + 32
            + 4 + Self::MAX_ID
            + 4 + Self::MAX_NAME
            + 4 + Self::MAX_URI
            + 8
            + 2
            + 2
            + 1
            + 1
            + 1
            + 1
            + 2
            + 4
            + 32
            + 8
            + 8
            + 1
    }
}

/// Per-UAV daily reward schedule (PDA: ["rates", uav]).
/// Either rate may be 0 (SOL-only, $UAV-only, both, or none).
#[account]
pub struct UavRewardRates {
    pub uav: Pubkey,
    /// Lamports per partnership slot per day
    pub daily_sol_lamports: u64,
    /// $UAV raw token units per partnership slot per day
    pub daily_uav_raw: u64,
    pub bump: u8,
}

impl UavRewardRates {
    pub fn space() -> usize {
        8 + 32 + 8 + 8 + 1
    }

    pub fn accrued(&self, slots: u16, last_claim_at: i64, now: i64) -> (u64, u64) {
        let elapsed = now.saturating_sub(last_claim_at).max(0) as u128;
        let slots = slots as u128;
        let sol = (self.daily_sol_lamports as u128)
            .saturating_mul(slots)
            .saturating_mul(elapsed)
            / 86_400u128;
        let uav = (self.daily_uav_raw as u128)
            .saturating_mul(slots)
            .saturating_mul(elapsed)
            / 86_400u128;
        (sol as u64, uav as u64)
    }
}

/// Per-(uav, owner) counter so a wallet can hold many partnerships on one UAV.
/// PDA: ["pidx", uav, owner]
#[account]
pub struct PartnerIndex {
    pub uav: Pubkey,
    pub owner: Pubkey,
    /// Next partnership index to allocate (0, 1, 2, …).
    pub next: u64,
    pub bump: u8,
}

impl PartnerIndex {
    pub fn space() -> usize {
        8 + 32 + 32 + 8 + 1
    }
}

/// One purchased partnership (usually 1 slot). PDA: ["partnership", uav, owner, index_le]
#[account]
pub struct Partnership {
    pub uav: Pubkey,
    pub owner: Pubkey,
    pub index: u64,
    pub slots: u16,
    pub entry_lamports: u64,
    pub status: PartnershipStatus,
    pub nft_mint: Pubkey,
    pub bought_at: i64,
    pub last_claim_at: i64,
    pub bump: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum PartnershipStatus {
    Active,
    PendingExit,
    Sold,
}

impl Partnership {
    pub fn space() -> usize {
        8 + 32 + 32 + 8 + 2 + 8 + 1 + 32 + 8 + 8 + 1
    }
}

#[account]
pub struct CertificateRecord {
    pub uav: Pubkey,
    pub owner: Pubkey,
    pub cert_id: String,
    pub cert_hash: [u8; 32],
    pub recorded_at: i64,
    pub bump: u8,
}

impl CertificateRecord {
    pub const MAX_ID: usize = 48;
    pub fn space() -> usize {
        8 + 32 + 32 + 4 + Self::MAX_ID + 32 + 8 + 1
    }
}

/// Per-wallet on-chain gate (ban / suspend). PDA: ["wallet", protocol, wallet]
#[account]
pub struct WalletGate {
    pub protocol: Pubkey,
    pub wallet: Pubkey,
    pub uav_banned: bool,
    pub claim_banned: bool,
    /// Unix timestamp; 0 = not suspended
    pub suspended_until: i64,
    pub bump: u8,
}

impl WalletGate {
    pub fn space() -> usize {
        8 + 32 + 32 + 1 + 1 + 8 + 1
    }

    pub fn assert_allowed(&self, need_uav: bool, need_claim: bool) -> Result<()> {
        let now = Clock::get()?.unix_timestamp;
        require!(
            self.suspended_until == 0 || now >= self.suspended_until,
            crate::errors::UavError::WalletSuspended
        );
        if need_uav {
            require!(!self.uav_banned, crate::errors::UavError::WalletBanned);
        }
        if need_claim {
            require!(!self.claim_banned, crate::errors::UavError::WalletBanned);
        }
        Ok(())
    }
}

/// Minimum $UAV holder balance for buy_partnership. PDA: ["holder", protocol]
#[account]
pub struct HolderPolicy {
    pub protocol: Pubkey,
    /// Raw token units (same decimals as reward mint). 0 = disabled.
    pub min_uav_raw: u64,
    pub bump: u8,
}

impl HolderPolicy {
    pub fn space() -> usize {
        8 + 32 + 8 + 1
    }
}

/// Enforce holder minimum when HolderPolicy account is initialized.
pub fn enforce_holder_min(
    policy_info: &AccountInfo,
    reward_config_info: &AccountInfo,
    buyer_ata_info: &AccountInfo,
    buyer: &Pubkey,
) -> Result<()> {
    if policy_info.data_is_empty() {
        return Ok(());
    }
    let mut pdata: &[u8] = &policy_info.try_borrow_data()?;
    let policy = HolderPolicy::try_deserialize(&mut pdata)?;
    if policy.min_uav_raw == 0 {
        return Ok(());
    }
    if reward_config_info.data_is_empty() {
        return Ok(());
    }
    let mut rdata: &[u8] = &reward_config_info.try_borrow_data()?;
    let reward_cfg = RewardConfig::try_deserialize(&mut rdata)?;
    require!(
        reward_cfg.mint != Pubkey::default(),
        crate::errors::UavError::MissingTokenAccounts
    );
    if buyer_ata_info.data_is_empty() {
        return Err(crate::errors::UavError::InsufficientHolderBalance.into());
    }
    let ata = anchor_spl::token::TokenAccount::try_deserialize(
        &mut &buyer_ata_info.try_borrow_data()?[..],
    )?;
    require!(ata.owner == *buyer, crate::errors::UavError::Unauthorized);
    require!(ata.mint == reward_cfg.mint, crate::errors::UavError::NftMismatch);
    require!(
        ata.amount >= policy.min_uav_raw,
        crate::errors::UavError::InsufficientHolderBalance
    );
    Ok(())
}

/// If wallet_gate account is uninitialized (empty), allow. Else enforce flags.
pub fn enforce_wallet_gate(info: &AccountInfo, need_uav: bool, need_claim: bool) -> Result<()> {
    if info.data_is_empty() {
        return Ok(());
    }
    let mut data: &[u8] = &info.try_borrow_data()?;
    let gate = WalletGate::try_deserialize(&mut data)?;
    gate.assert_allowed(need_uav, need_claim)
}

/// Per-UAV NFT collection + policy. PDA: ["nft_cfg", uav]
/// Mint/freeze authority is PDA: ["nft_auth", uav]
#[account]
pub struct UavNftConfig {
    pub uav: Pubkey,
    pub collection_mint: Pubkey,
    pub authority_bump: u8,
    /// When false, partnership NFTs stay locked (soulbound) — peer transfer blocked.
    pub transferable: bool,
    /// When true, list/buy listing instructions are allowed.
    pub marketplace_enabled: bool,
    /// Admin can always move / reassign regardless of transferable (custody).
    pub admin_can_transfer: bool,
    /// When false, mint_partnership_nft is disabled (core buy/claim unaffected).
    pub minting_enabled: bool,
    pub next_edition: u64,
    pub total_minted: u64,
    pub bump: u8,
    /// Metaplex seller fee in basis points (0..=10000). Admin-configurable per UAV.
    pub seller_fee_basis_points: u16,
    /// Metaplex Token Auth Rules set (optional). Transfers require uav_fun program authority.
    pub rule_set: Pubkey,
}

impl UavNftConfig {
    pub const LEGACY_SPACE: usize = 8 + 32 + 32 + 1 + 1 + 1 + 1 + 1 + 8 + 8 + 1;
    pub const WITH_ROYALTY_SPACE: usize = Self::LEGACY_SPACE + 2;
    pub fn space() -> usize {
        Self::WITH_ROYALTY_SPACE + 32
    }
}

/// On-chain registry for one partnership NFT. PDA: ["pnft", mint]
/// Source of truth for ownership + lock/list flags (SPL alone is not enough for policy).
#[account]
pub struct PartnershipNft {
    pub mint: Pubkey,
    pub uav: Pubkey,
    pub partnership: Pubkey,
    pub owner: Pubkey,
    pub edition: u64,
    pub frozen: bool,
    pub listed: bool,
    pub locked_by_admin: bool,
    /// Off-chain JSON (Storage) — image, mission, uav code, owner wallet, etc.
    pub metadata_uri: String,
    pub bump: u8,
}

impl PartnershipNft {
    /// Registry mirror of Metaplex URI — keep short; canonical JSON on metadata PDA.
    pub const MAX_URI: usize = 96;
    pub fn space() -> usize {
        8 + 32 + 32 + 32 + 32 + 8 + 1 + 1 + 1 + 4 + Self::MAX_URI + 1
    }

    pub fn assert_transferable_user(&self, cfg: &UavNftConfig) -> Result<()> {
        require!(!self.locked_by_admin, crate::errors::UavError::NftLocked);
        require!(!self.listed, crate::errors::UavError::NftListed);
        require!(
            cfg.transferable,
            crate::errors::UavError::NftTransfersDisabled
        );
        Ok(())
    }
}

/// Marketplace listing escrow metadata. PDA: ["listing", mint]
#[account]
pub struct NftListing {
    pub mint: Pubkey,
    pub uav: Pubkey,
    pub seller: Pubkey,
    pub price_lamports: u64,
    pub active: bool,
    pub created_at: i64,
    pub bump: u8,
}

impl NftListing {
    pub fn space() -> usize {
        8 + 32 + 32 + 32 + 8 + 1 + 8 + 1
    }
}

/// Timed auction escrow. PDA: ["auction", mint]
#[account]
pub struct NftAuction {
    pub mint: Pubkey,
    pub uav: Pubkey,
    pub seller: Pubkey,
    pub min_bid_lamports: u64,
    pub highest_bid_lamports: u64,
    pub highest_bidder: Pubkey,
    pub ends_at: i64,
    pub active: bool,
    pub settled: bool,
    pub created_at: i64,
    pub bump: u8,
}

impl NftAuction {
    pub fn space() -> usize {
        8 + 32 + 32 + 32 + 8 + 8 + 32 + 8 + 1 + 1 + 8 + 1
    }
}

// ── Staking (append-only; does not alter partnership / NFT layouts) ─────────

/// Max early-unstake penalty bands per tier.
pub const STAKE_PENALTY_BANDS: usize = 4;

/// Stake tier config. PDA: ["stake_tier", protocol, tier_id]
/// Principal sits in stake vault ATA; rewards in reward vault (SOL lamports + $UAV ATA).
#[account]
pub struct StakeTier {
    pub protocol: Pubkey,
    pub tier_id: String,
    pub name: String,
    /// Off-chain / Hangar link — empty if none. Does not require UavAccount.
    pub linked_uav_id: String,
    pub mint: Pubkey,
    pub lock_secs: u32,
    /// 0 = unlimited capacity
    pub max_total: u64,
    pub total_staked: u64,
    pub min_stake: u64,
    /// 0 = no per-position max
    pub max_stake_per_position: u64,
    /// $UAV raw accrued per 1e6 staked raw per day
    pub daily_uav_per_m: u64,
    /// Lamports accrued per 1e6 staked raw per day
    pub daily_sol_per_m: u64,
    pub accepting_stakes: bool,
    pub early_unstake_allowed: bool,
    pub penalty_band_count: u8,
    /// Elapsed secs from stake start (exclusive upper bound per band)
    pub penalty_until_secs: [u32; STAKE_PENALTY_BANDS],
    pub penalty_bps: [u16; STAKE_PENALTY_BANDS],
    pub stake_vault_bump: u8,
    pub reward_vault_bump: u8,
    pub bump: u8,
    pub active: bool,
}

impl StakeTier {
    pub const MAX_ID: usize = 32;
    pub const MAX_NAME: usize = 64;
    pub const MAX_UAV_ID: usize = 32;

    pub fn space() -> usize {
        8 + 32
            + 4 + Self::MAX_ID
            + 4 + Self::MAX_NAME
            + 4 + Self::MAX_UAV_ID
            + 32
            + 4
            + 8
            + 8
            + 8
            + 8
            + 8
            + 8
            + 1
            + 1
            + 1
            + (4 * STAKE_PENALTY_BANDS)
            + (2 * STAKE_PENALTY_BANDS)
            + 1
            + 1
            + 1
            + 1
    }

    /// Accrue rewards since last_claim_at for `amount` staked raw units.
    pub fn accrued(&self, amount: u64, last_claim_at: i64, now: i64) -> (u64, u64) {
        let elapsed = now.saturating_sub(last_claim_at).max(0) as u128;
        let amount = amount as u128;
        let den = 86_400u128 * 1_000_000u128;
        let sol = (self.daily_sol_per_m as u128)
            .saturating_mul(amount)
            .saturating_mul(elapsed)
            / den;
        let uav = (self.daily_uav_per_m as u128)
            .saturating_mul(amount)
            .saturating_mul(elapsed)
            / den;
        (
            u64::try_from(sol.min(u64::MAX as u128)).unwrap_or(u64::MAX),
            u64::try_from(uav.min(u64::MAX as u128)).unwrap_or(u64::MAX),
        )
    }

    /// Penalty bps if unstaking at `now` before unlock. Returns None if early exit blocked.
    pub fn early_penalty_bps(&self, started_at: i64, unlock_at: i64, now: i64) -> Option<u16> {
        if now >= unlock_at {
            return Some(0);
        }
        if !self.early_unstake_allowed {
            return None;
        }
        let elapsed = now.saturating_sub(started_at).max(0) as u32;
        let n = self.penalty_band_count.min(STAKE_PENALTY_BANDS as u8) as usize;
        for i in 0..n {
            if elapsed < self.penalty_until_secs[i] {
                return Some(self.penalty_bps[i]);
            }
        }
        if n > 0 {
            Some(self.penalty_bps[n - 1])
        } else {
            Some(0)
        }
    }
}

/// Per-(tier, owner) counter for multi-position stakes.
/// PDA: ["sidx", tier, owner]
#[account]
pub struct StakeIndex {
    pub tier: Pubkey,
    pub owner: Pubkey,
    pub next: u64,
    pub bump: u8,
}

impl StakeIndex {
    pub fn space() -> usize {
        8 + 32 + 32 + 8 + 1
    }
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, PartialEq, Eq)]
pub enum StakeStatus {
    Active,
    Closed,
}

/// One stake position. PDA: ["spos", tier, owner, index_le]
#[account]
pub struct StakePosition {
    pub tier: Pubkey,
    pub owner: Pubkey,
    pub index: u64,
    pub amount: u64,
    pub started_at: i64,
    pub unlock_at: i64,
    pub last_claim_at: i64,
    pub claimed_uav: u64,
    pub claimed_sol: u64,
    pub status: StakeStatus,
    pub bump: u8,
}

impl StakePosition {
    pub fn space() -> usize {
        8 + 32 + 32 + 8 + 8 + 8 + 8 + 8 + 8 + 8 + 1 + 1
    }
}
