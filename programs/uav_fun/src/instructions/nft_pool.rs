//! Reclaim partnership NFT into program pool (nft_auth escrow) on sell / exit.
//! Assign pooled NFT to a new partner instead of minting a fresh edition.
use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{sysvar_instructions_id, TOKEN_METADATA_PROGRAM_ID};
use crate::instructions::nft_helpers::{assert_pnft_accounts, transfer_partnership_token};
use crate::state::{
    Partnership, PartnershipNft, PartnershipStatus, Protocol, UavAccount, UavNftConfig,
};
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::Token;

/// Owner signs → NFT moves to nft_auth escrow pool for later reassignment.
#[derive(Accounts)]
#[instruction(partnership_index: u64)]
pub struct ReclaimPartnershipNft<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,

    #[account(seeds = [b"protocol"], bump = protocol.bump, constraint = !protocol.paused @ UavError::Paused)]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()], bump = uav.bump)]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(seeds = [b"nft_cfg", uav.key().as_ref()], bump = nft_config.bump, has_one = uav)]
    pub nft_config: Box<Account<'info, UavNftConfig>>,

    /// CHECK: nft auth (pool escrow owner)
    #[account(seeds = [b"nft_auth", uav.key().as_ref()], bump = nft_config.authority_bump)]
    pub nft_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [
            b"partnership",
            uav.key().as_ref(),
            owner.key().as_ref(),
            &partnership_index.to_le_bytes()
        ],
        bump = partnership.bump,
        constraint = partnership.owner == owner.key() @ UavError::Unauthorized,
        constraint = (partnership.status == PartnershipStatus::Active
            || partnership.status == PartnershipStatus::PendingExit) @ UavError::PartnershipNotActive
    )]
    pub partnership: Box<Account<'info, Partnership>>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.owner == owner.key() @ UavError::Unauthorized,
        constraint = partnership_nft.uav == uav.key() @ UavError::NftMismatch,
        constraint = !partnership_nft.locked_by_admin @ UavError::NftLocked,
        constraint = !partnership_nft.listed @ UavError::NftListed
    )]
    pub partnership_nft: Box<Account<'info, PartnershipNft>>,

    /// CHECK: owner ATA
    #[account(mut)]
    pub owner_ata: UncheckedAccount<'info>,

    /// CHECK: escrow ATA (authority = nft_auth)
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,

    /// CHECK: metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,
    /// CHECK: owner token record
    #[account(mut)]
    pub owner_token_record: UncheckedAccount<'info>,
    /// CHECK: escrow token record
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,

    /// CHECK: instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,
    /// CHECK: mpl
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_reclaim(ctx: Context<ReclaimPartnershipNft>, _partnership_index: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::reclaim_partnership_nft");
    let mint = ctx.accounts.nft_mint.key();
    require_keys_eq!(
        ctx.accounts.partnership.nft_mint,
        mint,
        UavError::NftMismatch
    );
    require_keys_eq!(
        ctx.accounts.partnership_nft.partnership,
        ctx.accounts.partnership.key(),
        UavError::NftMismatch
    );

    assert_pnft_accounts(
        &mint,
        &ctx.accounts.owner_ata.key(),
        &ctx.accounts.escrow_ata.key(),
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.owner_token_record.key(),
        &ctx.accounts.escrow_token_record.key(),
    )?;

    let uav_key = ctx.accounts.uav.key();
    let auth_bump = ctx.accounts.nft_config.authority_bump;
    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];

    transfer_partnership_token(
        &ctx.accounts.token_program,
        ctx.accounts.associated_token_program.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.owner_ata.to_account_info(),
        ctx.accounts.escrow_ata.to_account_info(),
        ctx.accounts.owner.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.owner_token_record.to_account_info(),
        ctx.accounts.escrow_token_record.to_account_info(),
        ctx.accounts.owner.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        auth_seeds,
        ctx.accounts.partnership_nft.frozen,
        false, // no Metaplex relock in escrow (PDA custody)
    )?;

    let auth = ctx.accounts.nft_authority.key();
    let pnft = &mut ctx.accounts.partnership_nft;
    pnft.owner = auth;
    pnft.listed = true; // pooled in escrow (not a marketplace listing)
    pnft.frozen = false;
    pnft.partnership = Pubkey::default();

    ctx.accounts.partnership.nft_mint = Pubkey::default();

    emit!(PartnershipNftReclaimed {
        mint,
        uav: uav_key,
        owner: ctx.accounts.owner.key(),
    });
    Ok(())
}

/// Assign a pooled NFT from nft_auth escrow → new partner (reuse edition).
#[derive(Accounts)]
#[instruction(partnership_index: u64)]
pub struct AssignPooledNft<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// CHECK: receiving partner (may equal payer)
    pub partner: UncheckedAccount<'info>,

    #[account(seeds = [b"protocol"], bump = protocol.bump, constraint = !protocol.paused @ UavError::Paused)]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()], bump = uav.bump)]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav,
        constraint = nft_config.minting_enabled @ UavError::NftMintingDisabled
    )]
    pub nft_config: Box<Account<'info, UavNftConfig>>,

    /// CHECK: nft auth
    #[account(seeds = [b"nft_auth", uav.key().as_ref()], bump = nft_config.authority_bump)]
    pub nft_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [
            b"partnership",
            uav.key().as_ref(),
            partner.key().as_ref(),
            &partnership_index.to_le_bytes()
        ],
        bump = partnership.bump,
        constraint = partnership.owner == partner.key() @ UavError::Unauthorized,
        constraint = partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive,
        constraint = partnership.nft_mint == Pubkey::default() @ UavError::NftAlreadyMinted
    )]
    pub partnership: Box<Account<'info, Partnership>>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.uav == uav.key() @ UavError::NftMismatch,
        constraint = partnership_nft.listed @ UavError::InvalidListing,
        constraint = partnership_nft.owner == nft_authority.key() @ UavError::Unauthorized
    )]
    pub partnership_nft: Box<Account<'info, PartnershipNft>>,

    /// CHECK: escrow ATA
    #[account(mut)]
    pub escrow_ata: UncheckedAccount<'info>,

    /// CHECK: partner ATA
    #[account(mut)]
    pub partner_ata: UncheckedAccount<'info>,

    /// CHECK: metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,
    /// CHECK: edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,
    /// CHECK: escrow token record
    #[account(mut)]
    pub escrow_token_record: UncheckedAccount<'info>,
    /// CHECK: partner token record
    #[account(mut)]
    pub partner_token_record: UncheckedAccount<'info>,

    /// CHECK: instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,
    /// CHECK: mpl
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_assign(ctx: Context<AssignPooledNft>, _partnership_index: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::assign_pooled_nft");
    let mint = ctx.accounts.nft_mint.key();
    let uav_key = ctx.accounts.uav.key();
    let partner = ctx.accounts.partner.key();

    assert_pnft_accounts(
        &mint,
        &ctx.accounts.escrow_ata.key(),
        &ctx.accounts.partner_ata.key(),
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.escrow_token_record.key(),
        &ctx.accounts.partner_token_record.key(),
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
        ctx.accounts.partner_ata.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.partner.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.escrow_token_record.to_account_info(),
        ctx.accounts.partner_token_record.to_account_info(),
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        auth_seeds,
        ctx.accounts.partnership_nft.frozen,
        freeze_again,
    )?;

    let partnership_key = ctx.accounts.partnership.key();
    let pnft = &mut ctx.accounts.partnership_nft;
    pnft.owner = partner;
    pnft.partnership = partnership_key;
    pnft.listed = false;
    pnft.frozen = freeze_again;

    ctx.accounts.partnership.nft_mint = mint;

    emit!(PartnershipNftAssigned {
        mint,
        uav: uav_key,
        partner,
    });
    Ok(())
}

#[event]
pub struct PartnershipNftReclaimed {
    pub mint: Pubkey,
    pub uav: Pubkey,
    pub owner: Pubkey,
}

#[event]
pub struct PartnershipNftAssigned {
    pub mint: Pubkey,
    pub uav: Pubkey,
    pub partner: Pubkey,
}
