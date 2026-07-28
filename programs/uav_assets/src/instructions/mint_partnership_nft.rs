use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::invoke;
use anchor_lang::system_program::{create_account, CreateAccount};
use anchor_spl::associated_token::spl_associated_token_account::instruction::create_associated_token_account_idempotent;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{Mint, Token};
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{
    create_v1_pnft, master_edition_pda, metadata_pda, mint_v1_pnft, sysvar_instructions_id,
    token_record_pda, truncate_meta, verify_collection_v1, TOKEN_AUTH_RULES_PROGRAM_ID,
    TOKEN_METADATA_PROGRAM_ID,
};
use crate::instructions::nft_helpers::freeze_ata;
use crate::state::{
    Partnership, PartnershipNft, PartnershipStatus, Protocol, UavAccount, UavNftConfig,
};

/// Mint partnership NFT (1/1, decimals=0) to partner ATA.
/// Mint PDA: ["pnft_mint", uav, edition_le_bytes]
/// Registry PDA: ["pnft", mint]
#[derive(Accounts)]
pub struct MintPartnershipNft<'info> {
    #[account(mut)]
    pub payer: Signer<'info>,

    /// Partner who receives the NFT (must match partnership.owner)
    #[account(mut)]
    pub partner: Signer<'info>,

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
        mut,
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav @ UavError::NftMismatch
    )]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: mint/freeze authority PDA
    #[account(
        seeds = [b"nft_auth", uav.key().as_ref()],
        bump = nft_config.authority_bump
    )]
    pub nft_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [b"partnership", uav.key().as_ref(), partner.key().as_ref()],
        seeds::program = uav_core::ID,
        bump = partnership.bump,
        constraint = partnership.owner == partner.key() @ UavError::Unauthorized,
        constraint = partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive,
        constraint = partnership.nft_mint == Pubkey::default() @ UavError::NftAlreadyMinted
    )]
    pub partnership: Account<'info, Partnership>,

    /// CHECK: NFT mint PDA — created below
    #[account(mut)]
    pub nft_mint: UncheckedAccount<'info>,

    #[account(
        init,
        payer = payer,
        space = PartnershipNft::space(),
        seeds = [b"pnft", nft_mint.key().as_ref()],
        bump
    )]
    pub partnership_nft: Account<'info, PartnershipNft>,

    /// CHECK: partner ATA — created idempotently in handler after mint exists
    #[account(mut)]
    pub partner_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata PDA ["metadata", mpl, mint]
    #[account(mut)]
    pub metadata: UncheckedAccount<'info>,

    /// CHECK: Metaplex master edition PDA ["metadata", mpl, mint, "edition"]
    #[account(mut)]
    pub master_edition: UncheckedAccount<'info>,

    /// CHECK: UAV collection mint (parent) from nft_config
    #[account(
        constraint = collection_mint.key() == nft_config.collection_mint @ UavError::NftMismatch
    )]
    pub collection_mint: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata PDA for collection mint
    #[account(mut)]
    pub collection_metadata: UncheckedAccount<'info>,

    /// CHECK: Metaplex master edition PDA for collection mint
    #[account(mut)]
    pub collection_master_edition: UncheckedAccount<'info>,

    /// CHECK: Token Record PDA for pNFT (owner ATA)
    #[account(mut)]
    pub token_record: UncheckedAccount<'info>,

    /// CHECK: Instructions sysvar (required by CreateV1 / MintV1)
    #[account(address = sysvar_instructions_id())]
    pub sysvar_instructions: UncheckedAccount<'info>,

    /// CHECK: Metaplex Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    /// CHECK: Metaplex auth rule set (must match nft_config.rule_set)
    pub auth_rules: UncheckedAccount<'info>,

    /// CHECK: Token Auth Rules program
    #[account(address = TOKEN_AUTH_RULES_PROGRAM_ID)]
    pub auth_rules_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn handler(ctx: Context<MintPartnershipNft>, metadata_uri: String) -> Result<()> {
    msg!("uav.fun::mint_partnership_nft");
    require!(
        ctx.accounts.nft_config.minting_enabled,
        UavError::NftMintingDisabled
    );
    require!(
        metadata_uri.len() <= PartnershipNft::MAX_URI,
        UavError::StringTooLong
    );

    let uav_key = ctx.accounts.uav.key();
    let edition = ctx.accounts.nft_config.next_edition;
    let edition_bytes = edition.to_le_bytes();
    let (expected_mint, mint_bump) = Pubkey::find_program_address(
        &[b"pnft_mint", uav_key.as_ref(), edition_bytes.as_ref()],
        ctx.program_id,
    );
    require_keys_eq!(expected_mint, ctx.accounts.nft_mint.key(), UavError::NftMismatch);

    let (expected_ata, _) = Pubkey::find_program_address(
        &[
            ctx.accounts.partner.key().as_ref(),
            anchor_spl::token::ID.as_ref(),
            expected_mint.as_ref(),
        ],
        &anchor_spl::associated_token::ID,
    );
    require_keys_eq!(expected_ata, ctx.accounts.partner_ata.key(), UavError::NftMismatch);

    let (expected_metadata, _) = metadata_pda(&expected_mint);
    let (expected_edition, _) = master_edition_pda(&expected_mint);
    require_keys_eq!(
        expected_metadata,
        ctx.accounts.metadata.key(),
        UavError::NftMismatch
    );
    require_keys_eq!(
        expected_edition,
        ctx.accounts.master_edition.key(),
        UavError::NftMismatch
    );

    let collection_mint_key = ctx.accounts.nft_config.collection_mint;
    let (expected_coll_meta, _) = metadata_pda(&collection_mint_key);
    let (expected_coll_edition, _) = master_edition_pda(&collection_mint_key);
    require_keys_eq!(
        expected_coll_meta,
        ctx.accounts.collection_metadata.key(),
        UavError::NftMismatch
    );
    require_keys_eq!(
        expected_coll_edition,
        ctx.accounts.collection_master_edition.key(),
        UavError::NftMismatch
    );

    let (expected_token_record, _) = token_record_pda(&expected_mint, &expected_ata);
    require_keys_eq!(
        expected_token_record,
        ctx.accounts.token_record.key(),
        UavError::NftMismatch
    );

    let rent = Rent::get()?;
    let space = Mint::LEN;
    let lamports = rent.minimum_balance(space);
    let mint_seeds: &[&[u8]] = &[
        b"pnft_mint",
        uav_key.as_ref(),
        edition_bytes.as_ref(),
        &[mint_bump],
    ];
    create_account(
        CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            CreateAccount {
                from: ctx.accounts.payer.to_account_info(),
                to: ctx.accounts.nft_mint.to_account_info(),
            },
            &[mint_seeds],
        ),
        lamports,
        space as u64,
        ctx.accounts.token_program.key,
    )?;

    let auth = ctx.accounts.nft_authority.key();
    let ix = anchor_spl::token::spl_token::instruction::initialize_mint2(
        ctx.accounts.token_program.key,
        ctx.accounts.nft_mint.key,
        &auth,
        Some(&auth),
        0,
    )?;
    anchor_lang::solana_program::program::invoke_signed(
        &ix,
        &[
            ctx.accounts.nft_mint.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
        ],
        &[mint_seeds],
    )?;

    // Create partner ATA if missing (payer = partner or payer signer)
    if ctx.accounts.partner_ata.data_is_empty() {
        let ix = create_associated_token_account_idempotent(
            ctx.accounts.payer.key,
            ctx.accounts.partner.key,
            ctx.accounts.nft_mint.key,
            ctx.accounts.token_program.key,
        );
        invoke(
            &ix,
            &[
                ctx.accounts.payer.to_account_info(),
                ctx.accounts.partner_ata.to_account_info(),
                ctx.accounts.partner.to_account_info(),
                ctx.accounts.nft_mint.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.associated_token_program.to_account_info(),
            ],
        )?;
    }

    let auth_bump = ctx.accounts.nft_config.authority_bump;
    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];
    let royalty = ctx.accounts.nft_config.seller_fee_basis_points.min(10_000);
    let rule_set = ctx.accounts.nft_config.rule_set;
    let rs_opt = if rule_set == Pubkey::default() {
        None
    } else {
        require_keys_eq!(
            rule_set,
            ctx.accounts.auth_rules.key(),
            UavError::NftMismatch
        );
        Some(rule_set)
    };
    let auth_prog = rs_opt.map(|_| ctx.accounts.auth_rules_program.to_account_info());
    let auth_acct = rs_opt.map(|_| ctx.accounts.auth_rules.to_account_info());

    // Metaplex CreateV1 → ProgrammableNonFungible (pNFT) + Master Edition
    let uav_name = ctx.accounts.uav.name.clone();
    let name = truncate_meta(&format!("{} Partnership #{}", uav_name, edition), 32);
    let symbol = truncate_meta("UAVP", 10);
    create_v1_pnft(
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        name,
        symbol,
        metadata_uri.clone(),
        royalty,
        collection_mint_key,
        rs_opt,
        auth_seeds,
    )?;

    // MintV1 — 1 token into partner ATA + TokenRecord
    mint_v1_pnft(
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.partner_ata.to_account_info(),
        ctx.accounts.partner.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.master_edition.to_account_info(),
        ctx.accounts.token_record.to_account_info(),
        ctx.accounts.nft_mint.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.associated_token_program.to_account_info(),
        auth_seeds,
    )?;

    verify_collection_v1(
        ctx.accounts.token_metadata_program.to_account_info(),
        ctx.accounts.metadata.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.payer.to_account_info(),
        ctx.accounts.collection_mint.to_account_info(),
        ctx.accounts.collection_metadata.to_account_info(),
        ctx.accounts.collection_master_edition.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.sysvar_instructions.to_account_info(),
        auth_seeds,
    )?;

    // Auth Rules (rule_set) enforce Transfer:Owner via program-owned nft_auth.
    // Metaplex LockV1 requires TokenOwner authority — skip lock; use SPL freeze when soulbound.
    let should_freeze = !ctx.accounts.nft_config.transferable;
    if should_freeze {
        let _ = freeze_ata(
            &ctx.accounts.token_program,
            ctx.accounts.partner_ata.to_account_info(),
            ctx.accounts.nft_mint.to_account_info(),
            ctx.accounts.nft_authority.to_account_info(),
            &[auth_seeds],
        );
    }

    let mint_key = ctx.accounts.nft_mint.key();
    let partner_key = ctx.accounts.partner.key();
    let partnership_key = ctx.accounts.partnership.key();

    let reg = &mut ctx.accounts.partnership_nft;
    reg.mint = mint_key;
    reg.uav = uav_key;
    reg.partnership = partnership_key;
    reg.owner = partner_key;
    reg.edition = edition;
    reg.frozen = should_freeze;
    reg.listed = false;
    reg.locked_by_admin = false;
    reg.metadata_uri = metadata_uri.clone();
    reg.bump = ctx.bumps.partnership_nft;

    ctx.accounts.partnership.nft_mint = mint_key;

    let cfg = &mut ctx.accounts.nft_config;
    cfg.next_edition = cfg
        .next_edition
        .checked_add(1)
        .ok_or(UavError::MathOverflow)?;
    cfg.total_minted = cfg
        .total_minted
        .checked_add(1)
        .ok_or(UavError::MathOverflow)?;

    emit!(PartnershipNftMinted {
        uav: uav_key,
        partner: partner_key,
        mint: mint_key,
        edition,
        frozen: should_freeze,
        metadata_uri,
    });
    Ok(())
}

#[event]
pub struct PartnershipNftMinted {
    pub uav: Pubkey,
    pub partner: Pubkey,
    pub mint: Pubkey,
    pub edition: u64,
    pub frozen: bool,
    pub metadata_uri: String,
}
