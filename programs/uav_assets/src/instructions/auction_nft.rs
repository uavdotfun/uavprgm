//! Timed NFT auctions: create → bid (escrow SOL on auction PDA) → settle / cancel.
use anchor_lang::prelude::*;
use anchor_lang::system_program;
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{
    master_edition_pda, metadata_pda, sysvar_instructions_id, token_record_pda,
    TOKEN_AUTH_RULES_PROGRAM_ID, TOKEN_METADATA_PROGRAM_ID,
};
use crate::instructions::nft_helpers::transfer_partnership_token;
use crate::state::{
    NftAuction, PartnershipNft, PartnershipStatus, Protocol, UavAccount, UavNftConfig,
};
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::Token;

fn assert_meta(
    mint: &Pubkey,
    from_ata: &Pubkey,
    to_ata: &Pubkey,
    metadata: &Pubkey,
    edition: &Pubkey,
    from_tr: &Pubkey,
    to_tr: &Pubkey,
) -> Result<()> {
    let (em, _) = metadata_pda(mint);
    let (ee, _) = master_edition_pda(mint);
    let (ef, _) = token_record_pda(mint, from_ata);
    let (et, _) = token_record_pda(mint, to_ata);
    require_keys_eq!(em, *metadata, UavError::NftMismatch);
    require_keys_eq!(ee, *edition, UavError::NftMismatch);
    require_keys_eq!(ef, *from_tr, UavError::NftMismatch);
    require_keys_eq!(et, *to_tr, UavError::NftMismatch);
    Ok(())
}

/// Create auction — NFT → escrow; bid SOL held on auction PDA.
#[derive(Accounts)]
pub struct CreateAuction<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,

    #[account(seeds = [b"protocol"],
        seeds::program = uav_core::ID, bump = protocol.bump, constraint = !protocol.paused @ UavError::Paused)]
    pub protocol: Account<'info, Protocol>,

    #[account(seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID, bump = uav.bump)]
    pub uav: Account<'info, UavAccount>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav,
        constraint = nft_config.marketplace_enabled @ UavError::MarketplaceDisabled
    )]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: escrow owner
    #[account(seeds = [b"nft_auth", uav.key().as_ref()], bump = nft_config.authority_bump)]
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
    pub partnership_nft: Account<'info, PartnershipNft>,

    #[account(
        init,
        payer = seller,
        space = NftAuction::space(),
        seeds = [b"auction", nft_mint.key().as_ref()],
        bump
    )]
    pub auction: Account<'info, NftAuction>,

    /// CHECK: seller ATA
    #[account(mut)]
    pub seller_ata: UncheckedAccount<'info>,
    /// CHECK: escrow ATA
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,
    /// CHECK: metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,
    /// CHECK: seller token record
    #[account(mut)]
    pub seller_token_record: UncheckedAccount<'info>,
    /// CHECK: escrow token record
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,
    /// CHECK: sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,
    /// CHECK: token metadata
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,
    pub auth_rules: UncheckedAccount<'info>,
    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_create(
    ctx: Context<CreateAuction>,
    min_bid_lamports: u64,
    duration_secs: i64,
) -> Result<()> {
    msg!("uav.fun::create_auction");
    require!(min_bid_lamports > 0, UavError::InvalidSlots);
    require!(duration_secs >= 60 && duration_secs <= 30 * 24 * 3600, UavError::InvalidAuction);
    let now = Clock::get()?.unix_timestamp;
    let ends_at = now.checked_add(duration_secs).ok_or(UavError::MathOverflow)?;

    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    assert_meta(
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
        ctx.accounts.auth_rules_program.to_account_info(),
        ctx.accounts.auth_rules.to_account_info(),
        ctx.accounts.nft_config.rule_set,
        auth_seeds,
        ctx.accounts.partnership_nft.frozen,
        true,
    )?;

    let a = &mut ctx.accounts.auction;
    a.mint = mint;
    a.uav = uav_key;
    a.seller = ctx.accounts.seller.key();
    a.min_bid_lamports = min_bid_lamports;
    a.highest_bid_lamports = 0;
    a.highest_bidder = Pubkey::default();
    a.ends_at = ends_at;
    a.active = true;
    a.settled = false;
    a.created_at = now;
    a.bump = ctx.bumps.auction;

    ctx.accounts.partnership_nft.listed = true;
    ctx.accounts.partnership_nft.frozen = true;

    emit!(AuctionCreated {
        mint,
        seller: a.seller,
        min_bid_lamports,
        ends_at,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct PlaceBid<'info> {
    #[account(mut)]
    pub bidder: Signer<'info>,

    /// CHECK: previous highest bidder (refund target); may equal bidder or system if none
    #[account(mut)]
    pub previous_bidder: UncheckedAccount<'info>,

    #[account(seeds = [b"protocol"],
        seeds::program = uav_core::ID, bump = protocol.bump, constraint = !protocol.paused @ UavError::Paused)]
    pub protocol: Account<'info, Protocol>,

    #[account(seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID, bump = uav.bump)]
    pub uav: Account<'info, UavAccount>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        constraint = nft_config.marketplace_enabled @ UavError::MarketplaceDisabled
    )]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"auction", nft_mint.key().as_ref()],
        bump = auction.bump,
        constraint = auction.active @ UavError::InvalidAuction,
        constraint = !auction.settled @ UavError::InvalidAuction
    )]
    pub auction: Account<'info, NftAuction>,

    pub system_program: Program<'info, System>,
}

pub fn handler_bid(ctx: Context<PlaceBid>, amount: u64) -> Result<()> {
    msg!("uav.fun::place_bid amount={}", amount);
    let now = Clock::get()?.unix_timestamp;
    require!(now < ctx.accounts.auction.ends_at, UavError::AuctionEnded);

    let min_needed = if ctx.accounts.auction.highest_bid_lamports == 0 {
        ctx.accounts.auction.min_bid_lamports
    } else {
        ctx.accounts
            .auction
            .highest_bid_lamports
            .checked_add(1)
            .ok_or(UavError::MathOverflow)?
    };
    require!(amount >= min_needed, UavError::BidTooLow);

    let prev = ctx.accounts.auction.highest_bidder;
    let prev_amt = ctx.accounts.auction.highest_bid_lamports;
    if prev != Pubkey::default() {
        require_keys_eq!(
            prev,
            ctx.accounts.previous_bidder.key(),
            UavError::Unauthorized
        );
    }

    // Pull new bid onto auction PDA
    system_program::transfer(
        CpiContext::new(
            ctx.accounts.system_program.to_account_info(),
            system_program::Transfer {
                from: ctx.accounts.bidder.to_account_info(),
                to: ctx.accounts.auction.to_account_info(),
            },
        ),
        amount,
    )?;

    // Refund previous highest bid from auction PDA lamports
    if prev != Pubkey::default() && prev_amt > 0 {
        let auction_info = ctx.accounts.auction.to_account_info();
        let prev_info = ctx.accounts.previous_bidder.to_account_info();
        **auction_info.try_borrow_mut_lamports()? = auction_info
            .lamports()
            .checked_sub(prev_amt)
            .ok_or(UavError::MathOverflow)?;
        **prev_info.try_borrow_mut_lamports()? = prev_info
            .lamports()
            .checked_add(prev_amt)
            .ok_or(UavError::MathOverflow)?;
    }

    let a = &mut ctx.accounts.auction;
    a.highest_bid_lamports = amount;
    a.highest_bidder = ctx.accounts.bidder.key();

    emit!(AuctionBid {
        mint: a.mint,
        bidder: a.highest_bidder,
        amount,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct SettleAuction<'info> {
    #[account(mut)]
    pub settler: Signer<'info>,

    /// CHECK: auction seller
    #[account(mut)]
    pub seller: UncheckedAccount<'info>,

    /// CHECK: winning bidder (or seller if no bids)
    #[account(mut)]
    pub winner: UncheckedAccount<'info>,

    #[account(seeds = [b"protocol"],
        seeds::program = uav_core::ID, bump = protocol.bump, constraint = !protocol.paused @ UavError::Paused)]
    pub protocol: Account<'info, Protocol>,

    #[account(mut, seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID, bump = uav.bump)]
    pub uav: Account<'info, UavAccount>,

    #[account(seeds = [b"nft_cfg", uav.key().as_ref()], bump = nft_config.bump, has_one = uav)]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: nft auth
    #[account(seeds = [b"nft_auth", uav.key().as_ref()], bump = nft_config.authority_bump)]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: vault for royalty
    #[account(mut, seeds = [b"vault", uav.key().as_ref()],
        seeds::program = uav_core::ID, bump = uav.vault_bump)]
    pub vault: UncheckedAccount<'info>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.listed @ UavError::InvalidAuction
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,

    #[account(
        mut,
        seeds = [b"auction", nft_mint.key().as_ref()],
        bump = auction.bump,
        constraint = auction.active @ UavError::InvalidAuction,
        constraint = !auction.settled @ UavError::InvalidAuction,
        constraint = auction.seller == seller.key() @ UavError::Unauthorized,
        close = settler
    )]
    pub auction: Account<'info, NftAuction>,

    #[account(
        mut,
        seeds = [b"partnership", uav.key().as_ref(), seller.key().as_ref()],
        seeds::program = uav_core::ID,
        bump = from_partnership.bump,
        constraint = from_partnership.nft_mint == nft_mint.key() @ UavError::NftMismatch
    )]
    pub from_partnership: Account<'info, crate::state::Partnership>,

    #[account(
        init_if_needed,
        payer = settler,
        space = crate::state::Partnership::space(),
        seeds = [b"partnership", uav.key().as_ref(), winner.key().as_ref()],
        seeds::program = uav_core::ID,
        bump
    )]
    pub to_partnership: Account<'info, crate::state::Partnership>,

    /// CHECK: escrow ATA
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,
    /// CHECK: winner ATA
    #[account(mut)]
    pub winner_ata: UncheckedAccount<'info>,
    /// CHECK: metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,
    /// CHECK: escrow TR
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,
    /// CHECK: winner TR
    #[account(mut)]
    pub winner_token_record: UncheckedAccount<'info>,
    /// CHECK: sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,
    /// CHECK: mpl
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,
    pub auth_rules: UncheckedAccount<'info>,
    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_settle(ctx: Context<SettleAuction>) -> Result<()> {
    msg!("uav.fun::settle_auction");
    let now = Clock::get()?.unix_timestamp;
    require!(now >= ctx.accounts.auction.ends_at, UavError::AuctionNotEnded);

    let mint = ctx.accounts.nft_mint.key();
    let uav_key = ctx.accounts.uav.key();
    let seller = ctx.accounts.seller.key();
    let has_bid = ctx.accounts.auction.highest_bidder != Pubkey::default()
        && ctx.accounts.auction.highest_bid_lamports > 0;

    let recipient = if has_bid {
        require_keys_eq!(
            ctx.accounts.winner.key(),
            ctx.accounts.auction.highest_bidder,
            UavError::Unauthorized
        );
        ctx.accounts.winner.key()
    } else {
        require_keys_eq!(ctx.accounts.winner.key(), seller, UavError::Unauthorized);
        seller
    };

    let price = ctx.accounts.auction.highest_bid_lamports;
    let mut royalty = 0u64;

    if has_bid {
        // Move bid SOL off auction PDA → seller + vault (royalty)
        let bps = u64::from(ctx.accounts.nft_config.seller_fee_basis_points.min(10_000));
        royalty = price
            .checked_mul(bps)
            .ok_or(UavError::MathOverflow)?
            .checked_div(10_000)
            .ok_or(UavError::MathOverflow)?;
        let seller_proceeds = price.checked_sub(royalty).ok_or(UavError::MathOverflow)?;
        let auction_info = ctx.accounts.auction.to_account_info();
        if seller_proceeds > 0 {
            let seller_info = ctx.accounts.seller.to_account_info();
            **auction_info.try_borrow_mut_lamports()? = auction_info
                .lamports()
                .checked_sub(seller_proceeds)
                .ok_or(UavError::MathOverflow)?;
            **seller_info.try_borrow_mut_lamports()? = seller_info
                .lamports()
                .checked_add(seller_proceeds)
                .ok_or(UavError::MathOverflow)?;
        }
        if royalty > 0 {
            let vault_info = ctx.accounts.vault.to_account_info();
            **auction_info.try_borrow_mut_lamports()? = auction_info
                .lamports()
                .checked_sub(royalty)
                .ok_or(UavError::MathOverflow)?;
            **vault_info.try_borrow_mut_lamports()? = vault_info
                .lamports()
                .checked_add(royalty)
                .ok_or(UavError::MathOverflow)?;
            ctx.accounts.uav.total_sol_in = ctx
                .accounts
                .uav
                .total_sol_in
                .checked_add(royalty)
                .ok_or(UavError::MathOverflow)?;
        }
    }

    assert_meta(
        &mint,
        &ctx.accounts.escrow_ata.key(),
        &ctx.accounts.winner_ata.key(),
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.escrow_token_record.key(),
        &ctx.accounts.winner_token_record.key(),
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
        ctx.accounts.winner_ata.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.winner.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.escrow_token_record.to_account_info(),
        ctx.accounts.winner_token_record.to_account_info(),
        ctx.accounts.settler.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.auth_rules_program.to_account_info(),
        ctx.accounts.auth_rules.to_account_info(),
        ctx.accounts.nft_config.rule_set,
        auth_seeds,
        true,
        freeze_again,
    )?;

    if has_bid {
        let slots = ctx.accounts.from_partnership.slots;
        let entry = ctx.accounts.from_partnership.entry_lamports;
        let bought_at = ctx.accounts.from_partnership.bought_at;
        let last_claim = ctx.accounts.from_partnership.last_claim_at;
        ctx.accounts.from_partnership.status = PartnershipStatus::Sold;
        ctx.accounts.from_partnership.nft_mint = Pubkey::default();

        let to = &mut ctx.accounts.to_partnership;
        if to.owner == Pubkey::default() {
            to.uav = uav_key;
            to.owner = recipient;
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
            to.owner = recipient;
            to.slots = slots;
            to.entry_lamports = entry;
            to.status = PartnershipStatus::Active;
            to.nft_mint = mint;
            to.bought_at = bought_at;
            to.last_claim_at = last_claim;
        }
        let reg = &mut ctx.accounts.partnership_nft;
        reg.owner = recipient;
        reg.partnership = ctx.accounts.to_partnership.key();
        reg.listed = false;
        reg.frozen = freeze_again;
    } else {
        let reg = &mut ctx.accounts.partnership_nft;
        reg.listed = false;
        reg.frozen = freeze_again;
    }

    emit!(AuctionSettled {
        mint,
        seller,
        winner: recipient,
        price_lamports: price,
        royalty_lamports: royalty,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct CancelAuction<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,

    #[account(seeds = [b"protocol"],
        seeds::program = uav_core::ID, bump = protocol.bump, constraint = !protocol.paused @ UavError::Paused)]
    pub protocol: Account<'info, Protocol>,

    #[account(seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID, bump = uav.bump)]
    pub uav: Account<'info, UavAccount>,

    #[account(seeds = [b"nft_cfg", uav.key().as_ref()], bump = nft_config.bump, has_one = uav)]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: nft auth
    #[account(seeds = [b"nft_auth", uav.key().as_ref()], bump = nft_config.authority_bump)]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.owner == seller.key() @ UavError::Unauthorized
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,

    #[account(
        mut,
        seeds = [b"auction", nft_mint.key().as_ref()],
        bump = auction.bump,
        constraint = auction.active @ UavError::InvalidAuction,
        constraint = auction.seller == seller.key() @ UavError::Unauthorized,
        close = seller
    )]
    pub auction: Account<'info, NftAuction>,

    /// CHECK: escrow ATA
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,
    /// CHECK: seller ATA
    #[account(mut)]
    pub seller_ata: UncheckedAccount<'info>,
    /// CHECK: metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,
    /// CHECK: escrow TR
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,
    /// CHECK: seller TR
    #[account(mut)]
    pub seller_token_record: UncheckedAccount<'info>,
    /// CHECK: sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,
    /// CHECK: mpl
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,
    pub auth_rules: UncheckedAccount<'info>,
    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_cancel(ctx: Context<CancelAuction>) -> Result<()> {
    msg!("uav.fun::cancel_auction");
    require!(
        ctx.accounts.auction.highest_bidder == Pubkey::default(),
        UavError::AuctionHasBids
    );

    let mint = ctx.accounts.nft_mint.key();
    let uav_key = ctx.accounts.uav.key();
    assert_meta(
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
        ctx.accounts.auth_rules_program.to_account_info(),
        ctx.accounts.auth_rules.to_account_info(),
        ctx.accounts.nft_config.rule_set,
        auth_seeds,
        true,
        freeze_again,
    )?;

    ctx.accounts.partnership_nft.listed = false;
    ctx.accounts.partnership_nft.frozen = freeze_again;

    emit!(AuctionCancelled {
        mint,
        seller: ctx.accounts.seller.key(),
    });
    Ok(())
}

#[event]
pub struct AuctionCreated {
    pub mint: Pubkey,
    pub seller: Pubkey,
    pub min_bid_lamports: u64,
    pub ends_at: i64,
}

#[event]
pub struct AuctionBid {
    pub mint: Pubkey,
    pub bidder: Pubkey,
    pub amount: u64,
}

#[event]
pub struct AuctionSettled {
    pub mint: Pubkey,
    pub seller: Pubkey,
    pub winner: Pubkey,
    pub price_lamports: u64,
    pub royalty_lamports: u64,
}

#[event]
pub struct AuctionCancelled {
    pub mint: Pubkey,
    pub seller: Pubkey,
}
