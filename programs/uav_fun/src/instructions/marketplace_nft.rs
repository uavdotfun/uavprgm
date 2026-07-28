use anchor_lang::prelude::*;
use anchor_lang::system_program;
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{sysvar_instructions_id, TOKEN_METADATA_PROGRAM_ID};
use crate::instructions::nft_helpers::{assert_pnft_accounts, transfer_partnership_token};
use crate::state::{
    NftListing, PartnershipNft, Protocol, UavAccount, UavNftConfig,
};
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::Token;

/// Escrow ATA owned by nft_auth PDA holds listed NFTs.
/// List: seller → escrow. Buy: buyer pays vault, escrow → buyer + partnership reassignment later.
#[derive(Accounts)]
pub struct ListNft<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav,
        constraint = nft_config.marketplace_enabled @ UavError::MarketplaceDisabled
    )]
    pub nft_config: Box<Account<'info, UavNftConfig>>,

    /// CHECK: nft auth (escrow owner)
    #[account(
        seeds = [b"nft_auth", uav.key().as_ref()],
        bump = nft_config.authority_bump
    )]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.owner == seller.key() @ UavError::Unauthorized,
        constraint = !partnership_nft.locked_by_admin @ UavError::NftLocked,
        constraint = !partnership_nft.listed @ UavError::NftListed
    )]
    pub partnership_nft: Box<Account<'info, PartnershipNft>>,

    #[account(
        init,
        payer = seller,
        space = NftListing::space(),
        seeds = [b"listing", nft_mint.key().as_ref()],
        bump
    )]
    pub listing: Box<Account<'info, NftListing>>,

    /// CHECK: seller ATA
    #[account(mut)]
    pub seller_ata: UncheckedAccount<'info>,

    /// CHECK: escrow ATA (authority = nft_auth). Created off-chain / prior ix.
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Master edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: seller Token Record
    #[account(mut)]
    pub seller_token_record: UncheckedAccount<'info>,

    /// CHECK: escrow Token Record
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_list(ctx: Context<ListNft>, price_lamports: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::list_nft price={}", price_lamports);
    require!(price_lamports > 0, UavError::InvalidSlots);

    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    assert_pnft_accounts(
        &mint,
        &ctx.accounts.seller_ata.key(),
        &ctx.accounts.escrow_ata.key(),
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.seller_token_record.key(),
        &ctx.accounts.escrow_token_record.key(),
    )?;

    let auth_bump = ctx.accounts.nft_config.authority_bump;
    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];

    transfer_partnership_token(
        &ctx.accounts.token_program,
        ctx.accounts.associated_token_program.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.seller_ata.to_account_info(),
        ctx.accounts.escrow_ata.to_account_info(),
        ctx.accounts.seller.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.seller_token_record.to_account_info(),
        ctx.accounts.escrow_token_record.to_account_info(),
        ctx.accounts.seller.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        auth_seeds,
        ctx.accounts.partnership_nft.frozen,
        true,
    )?;

    let listing = &mut ctx.accounts.listing;
    listing.mint = mint;
    listing.uav = uav_key;
    listing.seller = ctx.accounts.seller.key();
    listing.price_lamports = price_lamports;
    listing.active = true;
    listing.created_at = Clock::get()?.unix_timestamp;
    listing.bump = ctx.bumps.listing;

    ctx.accounts.partnership_nft.listed = true;
    ctx.accounts.partnership_nft.frozen = true;

    emit!(NftListed {
        mint,
        seller: listing.seller,
        price_lamports,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct CancelListing<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav
    )]
    pub nft_config: Box<Account<'info, UavNftConfig>>,

    /// CHECK: nft auth
    #[account(
        seeds = [b"nft_auth", uav.key().as_ref()],
        bump = nft_config.authority_bump
    )]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.owner == seller.key() @ UavError::Unauthorized,
        constraint = partnership_nft.listed @ UavError::InvalidListing
    )]
    pub partnership_nft: Box<Account<'info, PartnershipNft>>,

    #[account(
        mut,
        seeds = [b"listing", nft_mint.key().as_ref()],
        bump = listing.bump,
        constraint = listing.active @ UavError::InvalidListing,
        constraint = listing.seller == seller.key() @ UavError::Unauthorized,
        close = seller
    )]
    pub listing: Box<Account<'info, NftListing>>,

    /// CHECK: escrow ATA
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,

    /// CHECK: seller ATA
    #[account(mut)]
    pub seller_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Master edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: escrow Token Record
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,

    /// CHECK: seller Token Record
    #[account(mut)]
    pub seller_token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_cancel(ctx: Context<CancelListing>) -> Result<()> {
    crate::uav_msg!("uav.fun::cancel_listing");
    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    assert_pnft_accounts(
        &mint,
        &ctx.accounts.escrow_ata.key(),
        &ctx.accounts.seller_ata.key(),
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.escrow_token_record.key(),
        &ctx.accounts.seller_token_record.key(),
    )?;

    let auth_bump = ctx.accounts.nft_config.authority_bump;
    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];
    let freeze_again = !ctx.accounts.nft_config.transferable;

    transfer_partnership_token(
        &ctx.accounts.token_program,
        ctx.accounts.associated_token_program.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.escrow_ata.to_account_info(),
        ctx.accounts.seller_ata.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.seller.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.escrow_token_record.to_account_info(),
        ctx.accounts.seller_token_record.to_account_info(),
        ctx.accounts.seller.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        auth_seeds,
        true,
        freeze_again,
    )?;

    ctx.accounts.partnership_nft.listed = false;
    ctx.accounts.partnership_nft.frozen = freeze_again;

    emit!(NftListingCancelled {
        mint: ctx.accounts.nft_mint.key(),
        seller: ctx.accounts.seller.key(),
    });
    Ok(())
}

/// Buy listed NFT: SOL → UAV vault; NFT escrow → buyer; partnership rights migrate.
#[derive(Accounts)]
pub struct BuyListedNft<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,

    /// CHECK: original seller (listing.seller)
    pub seller: UncheckedAccount<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        mut,
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav,
        constraint = nft_config.marketplace_enabled @ UavError::MarketplaceDisabled
    )]
    pub nft_config: Box<Account<'info, UavNftConfig>>,

    /// CHECK: nft auth
    #[account(
        seeds = [b"nft_auth", uav.key().as_ref()],
        bump = nft_config.authority_bump
    )]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: vault receives sale SOL
    #[account(
        mut,
        seeds = [b"vault", uav.key().as_ref()],
        bump = uav.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.listed @ UavError::InvalidListing
    )]
    pub partnership_nft: Box<Account<'info, PartnershipNft>>,

    #[account(
        mut,
        seeds = [b"listing", nft_mint.key().as_ref()],
        bump = listing.bump,
        constraint = listing.active @ UavError::InvalidListing,
        constraint = listing.seller == seller.key() @ UavError::Unauthorized,
        close = buyer
    )]
    pub listing: Box<Account<'info, NftListing>>,

    #[account(
        mut,
        seeds = [b"partnership", uav.key().as_ref(), seller.key().as_ref()],
        bump = from_partnership.bump,
        constraint = from_partnership.nft_mint == nft_mint.key() @ UavError::NftMismatch
    )]
    pub from_partnership: Account<'info, crate::state::Partnership>,

    #[account(
        init_if_needed,
        payer = buyer,
        space = crate::state::Partnership::space(),
        seeds = [b"partnership", uav.key().as_ref(), buyer.key().as_ref()],
        bump
    )]
    pub to_partnership: Account<'info, crate::state::Partnership>,

    /// CHECK: escrow ATA
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,

    /// CHECK: buyer ATA
    #[account(mut)]
    pub buyer_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Master edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: escrow Token Record
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,

    /// CHECK: buyer Token Record
    #[account(mut)]
    pub buyer_token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_buy(ctx: Context<BuyListedNft>) -> Result<()> {
    crate::uav_msg!("uav.fun::buy_listed_nft");
    let price = ctx.accounts.listing.price_lamports;
    require!(price > 0, UavError::InvalidListing);

    // TODO(nft-v2): split price → seller + royalty vault per seller_fee_basis_points
    system_program::transfer(
        CpiContext::new(
            ctx.accounts.system_program.to_account_info(),
            system_program::Transfer {
                from: ctx.accounts.buyer.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
            },
        ),
        price,
    )?;

    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    assert_pnft_accounts(
        &mint,
        &ctx.accounts.escrow_ata.key(),
        &ctx.accounts.buyer_ata.key(),
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.escrow_token_record.key(),
        &ctx.accounts.buyer_token_record.key(),
    )?;

    let auth_bump = ctx.accounts.nft_config.authority_bump;
    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];
    let freeze_again = !ctx.accounts.nft_config.transferable;

    transfer_partnership_token(
        &ctx.accounts.token_program,
        ctx.accounts.associated_token_program.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.escrow_ata.to_account_info(),
        ctx.accounts.buyer_ata.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.buyer.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.escrow_token_record.to_account_info(),
        ctx.accounts.buyer_token_record.to_account_info(),
        ctx.accounts.buyer.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        auth_seeds,
        true,
        freeze_again,
    )?;

    ctx.accounts.uav.total_sol_in = ctx
        .accounts
        .uav
        .total_sol_in
        .checked_add(price)
        .ok_or(UavError::MathOverflow)?;

    let buyer = ctx.accounts.buyer.key();
    let seller = ctx.accounts.seller.key();

    let slots = ctx.accounts.from_partnership.slots;
    let entry = ctx.accounts.from_partnership.entry_lamports;
    let bought_at = ctx.accounts.from_partnership.bought_at;
    let last_claim = ctx.accounts.from_partnership.last_claim_at;

    use crate::state::PartnershipStatus;
    ctx.accounts.from_partnership.status = PartnershipStatus::Sold;
    ctx.accounts.from_partnership.nft_mint = Pubkey::default();

    let to = &mut ctx.accounts.to_partnership;
    if to.owner == Pubkey::default() {
        to.uav = uav_key;
        to.owner = buyer;
        to.slots = slots;
        to.entry_lamports = entry;
        to.status = PartnershipStatus::Active;
        to.nft_mint = mint;
        to.bought_at = bought_at;
        to.last_claim_at = last_claim;
        to.bump = ctx.bumps.to_partnership;
    } else {
        require!(
            to.status != PartnershipStatus::Active || to.nft_mint == Pubkey::default(),
            UavError::NftAlreadyMinted
        );
        to.owner = buyer;
        to.slots = slots;
        to.entry_lamports = entry;
        to.status = PartnershipStatus::Active;
        to.nft_mint = mint;
        to.bought_at = bought_at;
        to.last_claim_at = last_claim;
    }

    let reg = &mut ctx.accounts.partnership_nft;
    reg.owner = buyer;
    reg.partnership = ctx.accounts.to_partnership.key();
    reg.listed = false;
    reg.frozen = freeze_again;

    emit!(NftSold {
        mint,
        seller,
        buyer,
        price_lamports: price,
    });
    Ok(())
}

#[event]
pub struct NftListed {
    pub mint: Pubkey,
    pub seller: Pubkey,
    pub price_lamports: u64,
}

#[event]
pub struct NftListingCancelled {
    pub mint: Pubkey,
    pub seller: Pubkey,
}

#[event]
pub struct NftSold {
    pub mint: Pubkey,
    pub seller: Pubkey,
    pub buyer: Pubkey,
    pub price_lamports: u64,
}
