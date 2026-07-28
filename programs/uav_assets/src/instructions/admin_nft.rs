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

/// Admin custody handoff: current owner + admin both sign.
#[derive(Accounts)]
pub struct AdminTransferNft<'info> {
    pub authority: Signer<'info>,

    #[account(mut)]
    pub payer: Signer<'info>,

    /// Current NFT holder (must sign)
    pub current_owner: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        seeds::program = uav_core::ID,
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID,
        bump = uav.bump
    )]
    pub uav: Account<'info, UavAccount>,

    #[account(
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav,
        constraint = nft_config.admin_can_transfer @ UavError::Unauthorized
    )]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: mint/freeze authority
    #[account(
        seeds = [b"nft_auth", uav.key().as_ref()],
        bump = nft_config.authority_bump
    )]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: NFT mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.mint == nft_mint.key() @ UavError::NftMismatch,
        constraint = partnership_nft.owner == current_owner.key() @ UavError::Unauthorized,
        constraint = !partnership_nft.listed @ UavError::NftListed
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,

    /// CHECK: source ATA
    #[account(mut)]
    pub from_ata: UncheckedAccount<'info>,

    /// CHECK: destination owner
    pub to_owner: UncheckedAccount<'info>,

    /// CHECK: destination ATA
    #[account(mut)]
    pub to_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Master edition
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: source Token Record
    #[account(mut)]
    pub from_token_record: UncheckedAccount<'info>,

    /// CHECK: dest Token Record
    #[account(mut)]
    pub to_token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub auth_rules: UncheckedAccount<'info>,

    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

fn assert_tr_meta(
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

pub fn handler_transfer(ctx: Context<AdminTransferNft>) -> Result<()> {
    msg!("uav.fun::admin_transfer_nft");
    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    let to_owner = ctx.accounts.to_owner.key();

    let (expected_to, _) = Pubkey::find_program_address(
        &[
            to_owner.as_ref(),
            anchor_spl::token::ID.as_ref(),
            mint.as_ref(),
        ],
        &anchor_spl::associated_token::ID,
    );
    require_keys_eq!(expected_to, ctx.accounts.to_ata.key(), UavError::NftMismatch);
    assert_tr_meta(
        &mint,
        &ctx.accounts.from_ata.key(),
        &expected_to,
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.from_token_record.key(),
        &ctx.accounts.to_token_record.key(),
    )?;

    if ctx.accounts.to_ata.data_is_empty() {
        let ix = create_associated_token_account_idempotent(
            ctx.accounts.payer.key,
            &to_owner,
            &mint,
            ctx.accounts.token_program.key,
        );
        invoke(
            &ix,
            &[
                ctx.accounts.payer.to_account_info(),
                ctx.accounts.to_ata.to_account_info(),
                ctx.accounts.to_owner.to_account_info(),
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
        ctx.accounts.current_owner.to_account_info(),
        ctx.accounts.to_owner.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.from_token_record.to_account_info(),
        ctx.accounts.to_token_record.to_account_info(),
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.auth_rules_program.to_account_info(),
        ctx.accounts.auth_rules.to_account_info(),
        ctx.accounts.nft_config.rule_set,
        auth_seeds,
        ctx.accounts.partnership_nft.frozen,
        freeze_again,
    )?;

    let reg = &mut ctx.accounts.partnership_nft;
    reg.owner = to_owner;
    reg.frozen = freeze_again;

    emit!(AdminNftTransferred {
        mint,
        from: ctx.accounts.current_owner.key(),
        to: to_owner,
    });
    Ok(())
}

/// Full reassignment: NFT + partnership rights → new wallet (admin + current owner).
#[derive(Accounts)]
pub struct AdminReassignPartnership<'info> {
    pub authority: Signer<'info>,

    #[account(mut)]
    pub payer: Signer<'info>,

    pub current_owner: Signer<'info>,

    /// CHECK: new owner wallet
    pub new_owner: UncheckedAccount<'info>,

    #[account(
        seeds = [b"protocol"],
        seeds::program = uav_core::ID,
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized,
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
        has_one = uav,
        constraint = nft_config.admin_can_transfer @ UavError::Unauthorized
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
        constraint = partnership_nft.owner == current_owner.key() @ UavError::Unauthorized,
        constraint = !partnership_nft.listed @ UavError::NftListed
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,

    #[account(
        mut,
        seeds = [b"partnership", uav.key().as_ref(), current_owner.key().as_ref()],
        seeds::program = uav_core::ID,
        bump = from_partnership.bump,
        constraint = from_partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive,
        constraint = from_partnership.nft_mint == nft_mint.key() @ UavError::NftMismatch
    )]
    pub from_partnership: Account<'info, Partnership>,

    #[account(
        init_if_needed,
        payer = payer,
        space = Partnership::space(),
        seeds = [b"partnership", uav.key().as_ref(), new_owner.key().as_ref()],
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

    /// CHECK: source Token Record
    #[account(mut)]
    pub from_token_record: UncheckedAccount<'info>,

    /// CHECK: dest Token Record
    #[account(mut)]
    pub to_token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    pub auth_rules: UncheckedAccount<'info>,

    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_reassign(ctx: Context<AdminReassignPartnership>) -> Result<()> {
    msg!("uav.fun::admin_reassign_partnership");
    require!(
        ctx.accounts.to_partnership.owner == Pubkey::default()
            || ctx.accounts.to_partnership.status != PartnershipStatus::Active
            || ctx.accounts.to_partnership.nft_mint == Pubkey::default(),
        UavError::NftAlreadyMinted
    );

    let uav_key = ctx.accounts.uav.key();
    let mint = ctx.accounts.nft_mint.key();
    let new_owner = ctx.accounts.new_owner.key();
    let (expected_to, _) = Pubkey::find_program_address(
        &[
            new_owner.as_ref(),
            anchor_spl::token::ID.as_ref(),
            mint.as_ref(),
        ],
        &anchor_spl::associated_token::ID,
    );
    require_keys_eq!(expected_to, ctx.accounts.to_ata.key(), UavError::NftMismatch);
    assert_tr_meta(
        &mint,
        &ctx.accounts.from_ata.key(),
        &expected_to,
        &ctx.accounts.metadata.key(),
        &ctx.accounts.master_edition.key(),
        &ctx.accounts.from_token_record.key(),
        &ctx.accounts.to_token_record.key(),
    )?;

    if ctx.accounts.to_ata.data_is_empty() {
        let ix = create_associated_token_account_idempotent(
            ctx.accounts.payer.key,
            &new_owner,
            &mint,
            ctx.accounts.token_program.key,
        );
        invoke(
            &ix,
            &[
                ctx.accounts.payer.to_account_info(),
                ctx.accounts.to_ata.to_account_info(),
                ctx.accounts.new_owner.to_account_info(),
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
        ctx.accounts.current_owner.to_account_info(),
        ctx.accounts.new_owner.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.from_token_record.to_account_info(),
        ctx.accounts.to_token_record.to_account_info(),
        ctx.accounts.payer.to_account_info(),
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
        to.owner = new_owner;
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
        to.owner = new_owner;
        to.slots = slots;
        to.entry_lamports = entry;
        to.status = PartnershipStatus::Active;
        to.nft_mint = mint;
        to.bought_at = bought_at;
        to.last_claim_at = last_claim;
    }

    let reg = &mut ctx.accounts.partnership_nft;
    reg.owner = new_owner;
    reg.partnership = ctx.accounts.to_partnership.key();
    reg.frozen = freeze_again;

    emit!(PartnershipReassigned {
        uav: uav_key,
        mint,
        from: ctx.accounts.current_owner.key(),
        to: new_owner,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct AdminLockNft<'info> {
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        seeds::program = uav_core::ID,
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID,
        bump = uav.bump
    )]
    pub uav: Account<'info, UavAccount>,

    /// CHECK: mint
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump = partnership_nft.bump,
        constraint = partnership_nft.uav == uav.key() @ UavError::NftMismatch
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,
}

pub fn handler_lock(ctx: Context<AdminLockNft>, locked: bool) -> Result<()> {
    msg!("uav.fun::admin_lock_nft locked={}", locked);
    ctx.accounts.partnership_nft.locked_by_admin = locked;
    emit!(NftLockUpdated {
        mint: ctx.accounts.nft_mint.key(),
        locked,
    });
    Ok(())
}

#[event]
pub struct AdminNftTransferred {
    pub mint: Pubkey,
    pub from: Pubkey,
    pub to: Pubkey,
}

#[event]
pub struct PartnershipReassigned {
    pub uav: Pubkey,
    pub mint: Pubkey,
    pub from: Pubkey,
    pub to: Pubkey,
}

#[event]
pub struct NftLockUpdated {
    pub mint: Pubkey,
    pub locked: bool,
}
