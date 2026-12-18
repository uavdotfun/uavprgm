use anchor_lang::prelude::*;

#[error_code]
pub enum UavError {
    #[msg("paused")]
    Paused,
    #[msg("unauth")]
    Unauthorized,
    #[msg("uav off")]
    UavUnavailable,
    #[msg("bad slots")]
    InvalidSlots,
    #[msg("bad pidx")]
    BadPartnershipIndex,
    #[msg("no partner")]
    PartnershipNotActive,
    #[msg("claim off")]
    ClaimClosed,
    #[msg("sell off")]
    InstantSellClosed,
    #[msg("overflow")]
    MathOverflow,
    #[msg("str long")]
    StringTooLong,
    #[msg("exit pend")]
    ExitAlreadyPending,
    #[msg("bad exit")]
    InvalidExitState,
    #[msg("low vault")]
    InsufficientVault,
    #[msg("soulbound")]
    NonTransferable,
    #[msg("no tokens")]
    MissingTokenAccounts,
    #[msg("banned")]
    WalletBanned,
    #[msg("suspended")]
    WalletSuspended,
    #[msg("claim cap")]
    ClaimExceedsAccrued,
    #[msg("no nft cfg")]
    NftConfigMissing,
    #[msg("minted")]
    NftAlreadyMinted,
    #[msg("no mint")]
    NftNotMinted,
    #[msg("xfer off")]
    NftTransfersDisabled,
    #[msg("locked")]
    NftLocked,
    #[msg("listed")]
    NftListed,
    #[msg("mkt off")]
    MarketplaceDisabled,
    #[msg("bad list")]
    InvalidListing,
    #[msg("nft mismatch")]
    NftMismatch,
    #[msg("mint off")]
    NftMintingDisabled,
    #[msg("low bal")]
    InsufficientHolderBalance,
    #[msg("bad auc")]
    InvalidAuction,
    #[msg("auc open")]
    AuctionNotEnded,
    #[msg("auc done")]
    AuctionEnded,
    #[msg("bid low")]
    BidTooLow,
    #[msg("has bids")]
    AuctionHasBids,
    #[msg("stake off")]
    StakingClosed,
    #[msg("stake lock")]
    StakeLocked,
    #[msg("stake amt")]
    InvalidStakeAmount,
    #[msg("stake cap")]
    StakeCapacity,
    #[msg("stake gone")]
    StakeNotActive,
    #[msg("bad bands")]
    InvalidPenaltyBands,
    /// Reward rates cannot change while capital is staked (prevents retroactive accrual).
    #[msg("stake rates frozen")]
    StakeRatesFrozen,
}
