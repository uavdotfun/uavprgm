use anchor_lang::prelude::*;

#[error_code]
pub enum UavError {
    #[msg("Protocol is paused")]
    Paused,
    #[msg("Unauthorized")]
    Unauthorized,
    #[msg("UAV is inactive or sold out")]
    UavUnavailable,
    #[msg("Invalid slots")]
    InvalidSlots,
    #[msg("Partnership not active")]
    PartnershipNotActive,
    #[msg("Claim is not open")]
    ClaimClosed,
    #[msg("Instant sell window closed")]
    InstantSellClosed,
    #[msg("Arithmetic overflow")]
    MathOverflow,
    #[msg("String too long")]
    StringTooLong,
    #[msg("Force-exit already pending")]
    ExitAlreadyPending,
    #[msg("Invalid force-exit state")]
    InvalidExitState,
    #[msg("Insufficient vault balance")]
    InsufficientVault,
    #[msg("NFT is non-transferable")]
    NonTransferable,
    #[msg("Missing token accounts for $UAV claim")]
    MissingTokenAccounts,
    #[msg("Wallet is banned from UAV actions")]
    WalletBanned,
    #[msg("Wallet is suspended")]
    WalletSuspended,
    #[msg("Claim exceeds accrued daily rewards")]
    ClaimExceedsAccrued,
    #[msg("NFT config not initialized for this UAV")]
    NftConfigMissing,
    #[msg("Partnership NFT already minted")]
    NftAlreadyMinted,
    #[msg("Partnership NFT not minted yet")]
    NftNotMinted,
    #[msg("NFT transfers are disabled for this UAV")]
    NftTransfersDisabled,
    #[msg("NFT is locked by admin / escrow")]
    NftLocked,
    #[msg("NFT is listed on marketplace")]
    NftListed,
    #[msg("Marketplace is disabled for this UAV")]
    MarketplaceDisabled,
    #[msg("Invalid NFT listing state")]
    InvalidListing,
    #[msg("NFT mint / registry mismatch")]
    NftMismatch,
    #[msg("NFT minting is disabled for this UAV")]
    NftMintingDisabled,
    #[msg("Wallet $UAV balance below holder minimum")]
    InsufficientHolderBalance,
    #[msg("Invalid auction state")]
    InvalidAuction,
    #[msg("Auction has not ended yet")]
    AuctionNotEnded,
    #[msg("Auction already ended")]
    AuctionEnded,
    #[msg("Bid too low")]
    BidTooLow,
    #[msg("Auction has active bids")]
    AuctionHasBids,
}
