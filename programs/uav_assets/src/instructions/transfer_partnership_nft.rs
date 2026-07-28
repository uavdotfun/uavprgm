use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::invoke;
use anchor_spl::associated_token::spl_associated_token_account::instruction::create_associated_token_account_idempotent;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::Token;
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{
    master_edition_pda, metadata_pda, sysvar_instructions_id, token_record_pda,
    TOKEN_AUTH_RULES_PROGRAM_ID, TOKEN_METADATA_PROGRAM_ID,
};
use crate::instructions::nft_helpers::transfer_partnership_token;
use crate::state::{
    Partnership, PartnershipNft, PartnershipStatus, Protocol, UavAccount, UavNftConfig,
};

/// Peer transfer when policy allows (transferable=true, not locked/listed).
/// Migrates partnership rights to the new owner PDA.
#[derive(Accounts)]
pub struct TransferPartnershipNft<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,

    /// CHECK: buyer wallet
    pub buyer: UncheckedAccount<'info>,

    #[account(
        seeds = [b"protocol"],
        seeds::program = uav_core::ID,
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        mut,
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID,
        bump = uav.bump
    )]
    pub uav: Account<'info, UavAccount>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav
    )]
    pub nft_config: Account<'info, UavNftConfig>,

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
        constraint = partnership_nft.owner == seller.key() @ UavError::Unauthorized
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,

    #[account(
        mut,
        seeds = [b"partnership", uav.key().as_ref(), seller.key().as_ref()],
        seeds::program = uav_core::ID,
        bump = from_partnership.bump,
        constraint = from_partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive,
        constraint = from_partnership.nft_mint == nft_mint.key() @ UavError::NftMismatch
    )]
    pub from_partnership: Account<'info, Partnership>,

    #[account(
        init_if_needed,
        payer = seller,
        space = Partnership::space(),
        seeds = [b"partnership", uav.key().as_ref(), buyer.key().as_ref()],
        seeds::program = uav_core::ID,
        bump
    )]
    pub to_partnership: Account<'info, Partnership>,

    /// CHECK: from ATA
    #[account(mut)]
    pub from_ata: UncheckedAccount<'info>,

    /// CHECK: to ATA
    #[account(mut)]
    pub to_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Master edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: source Token Record (pNFT)
    #[account(mut)]
    pub from_token_record: UncheckedAccount<'info>,

    /// CHECK: dest Token Record (pNFT)
    #[account(mut)]
    pub to_token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    /// CHECK: auth rule set
    pub auth_rules: UncheckedAccount<'info>,

    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<TransferPartnershipNft>) -> Result<()> {
    msg!("uav.fun::transfer_partnership_nft");
    ctx.accounts
        .partnership_nft
        .assert_transferable_user(&ctx.accounts.nft_config)?;

    require!(
        ctx.accounts.to_partnership.owner == Pubkey::default()
            || ctx.accounts.to_partnership.status != PartnershipStatus::Active
            || ctx.accounts.to_partnership.nft_mint == Pubkey::default(),
        UavError::NftAlreadyMinted
    );

    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    let buyer = ctx.accounts.buyer.key();
    let (expected_to, _) = Pubkey::find_program_address(
        &[
            buyer.as_ref(),
            anchor_spl::token::ID.as_ref(),
            mint.as_ref(),
        ],
        &anchor_spl::associated_token::ID,
    );
    require_keys_eq!(expected_to, ctx.accounts.to_ata.key(), UavError::NftMismatch);

    let (expected_meta, _) = metadata_pda(&mint);
    let (expected_edition, _) = master_edition_pda(&mint);
    let (expected_from_tr, _) = token_record_pda(&mint, &ctx.accounts.from_ata.key());
    let (expected_to_tr, _) = token_record_pda(&mint, &expected_to);
    require_keys_eq!(expected_meta, ctx.accounts.metadata.key(), UavError::NftMismatch);
    require_keys_eq!(
        expected_edition,
        ctx.accounts.master_edition.key(),
        UavError::NftMismatch
    );
    require_keys_eq!(
        expected_from_tr,
        ctx.accounts.from_token_record.key(),
        UavError::NftMismatch
    );
    require_keys_eq!(
        expected_to_tr,
        ctx.accounts.to_token_record.key(),
        UavError::NftMismatch
    );

    if ctx.accounts.to_ata.data_is_empty() {
        let ix = create_associated_token_account_idempotent(
            ctx.accounts.seller.key,
            &buyer,
            &mint,
            ctx.accounts.token_program.key,
        );
        invoke(
            &ix,
            &[
                ctx.accounts.seller.to_account_info(),
                ctx.accounts.to_ata.to_account_info(),
                ctx.accounts.buyer.to_account_info(),
                ctx.accounts.nft_mint.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.associated_token_program.to_account_info(),
            ],
        )?;
    }

    let auth_bump = ctx.accounts.nft_config.authority_bump;
    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];
    let freeze_again = !ctx.accounts.nft_config.transferable;

    transfer_partnership_token(
        &ctx.accounts.token_program,
        ctx.accounts.associated_token_program.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.from_ata.to_account_info(),
        ctx.accounts.to_ata.to_account_info(),
        ctx.accounts.seller.to_account_info(),
        ctx.accounts.buyer.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.from_token_record.to_account_info(),
        ctx.accounts.to_token_record.to_account_info(),
        ctx.accounts.seller.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.auth_rules_program.to_account_info(),
        ctx.accounts.auth_rules.to_account_info(),
        ctx.accounts.nft_config.rule_set,
        auth_seeds,
        ctx.accounts.partnership_nft.frozen,
        freeze_again,
    )?;

    let slots = ctx.accounts.from_partnership.slots;
    let entry = ctx.accounts.from_partnership.entry_lamports;
    let bought_at = ctx.accounts.from_partnership.bought_at;
    let last_claim = ctx.accounts.from_partnership.last_claim_at;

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
    reg.frozen = freeze_again;

    emit!(PartnershipNftTransferred {
        uav: uav_key,
        mint,
        from: ctx.accounts.seller.key(),
        to: buyer,
    });
    Ok(())
}

#[event]
pub struct PartnershipNftTransferred {
    pub uav: Pubkey,
    pub mint: Pubkey,
    pub from: Pubkey,
    pub to: Pubkey,
}
