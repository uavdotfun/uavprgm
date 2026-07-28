use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::invoke;
use anchor_lang::system_program::{create_account, CreateAccount};
use anchor_spl::associated_token::spl_associated_token_account::instruction::create_associated_token_account_idempotent;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{Mint, Token};
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{
    create_master_edition_v3, create_metadata_account_v3, master_edition_pda, metadata_pda,
    truncate_meta, TOKEN_METADATA_PROGRAM_ID,
};
use crate::instructions::nft_helpers::mint_one;
use crate::state::{Protocol, UavAccount, UavNftConfig};

/// Init per-UAV NFT collection mint + config.
/// Collection mint PDA: ["collection_mint", uav]
/// Mint/freeze authority PDA: ["nft_auth", uav]
#[derive(Accounts)]
pub struct InitUavNftConfig<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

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
        bump = uav.bump,
        has_one = protocol
    )]
    pub uav: Account<'info, UavAccount>,

    #[account(
        init,
        payer = authority,
        space = UavNftConfig::space(),
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump
    )]
    pub nft_config: Account<'info, UavNftConfig>,

    /// CHECK: PDA mint/freeze authority
    #[account(
        seeds = [b"nft_auth", uav.key().as_ref()],
        bump
    )]
    pub nft_authority: UncheckedAccount<'info>,

    /// CHECK: collection mint PDA — created below
    #[account(
        mut,
        seeds = [b"collection_mint", uav.key().as_ref()],
        bump
    )]
    pub collection_mint: UncheckedAccount<'info>,

    /// CHECK: Metaplex metadata PDA for collection mint
    #[account(mut)]
    pub collection_metadata: UncheckedAccount<'info>,

    /// CHECK: Metaplex master edition PDA for collection mint
    #[account(mut)]
    pub collection_master_edition: UncheckedAccount<'info>,

    /// CHECK: nft_authority ATA holding the single collection parent token
    #[account(mut)]
    pub collection_authority_ata: UncheckedAccount<'info>,

    /// CHECK: Metaplex Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub token_metadata_program: UncheckedAccount<'info>,

    /// CHECK: optional auth rule set (created off-chain; pubkey stored in nft_config)
    pub auth_rules: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

pub fn handler(ctx: Context<InitUavNftConfig>) -> Result<()> {
    msg!("uav.fun::init_uav_nft_config");
    let uav_key = ctx.accounts.uav.key();
    let auth_bump = ctx.bumps.nft_authority;
    let collection_bump = ctx.bumps.collection_mint;
    let rent = Rent::get()?;

    let space = Mint::LEN;
    let lamports = rent.minimum_balance(space);
    let seeds: &[&[u8]] = &[b"collection_mint", uav_key.as_ref(), &[collection_bump]];
    create_account(
        CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            CreateAccount {
                from: ctx.accounts.authority.to_account_info(),
                to: ctx.accounts.collection_mint.to_account_info(),
            },
            &[seeds],
        ),
        lamports,
        space as u64,
        ctx.accounts.token_program.key,
    )?;

    let auth_key = ctx.accounts.nft_authority.key();
    let ix = anchor_spl::token::spl_token::instruction::initialize_mint2(
        ctx.accounts.token_program.key,
        ctx.accounts.collection_mint.key,
        &auth_key,
        Some(&auth_key),
        0,
    )?;
    anchor_lang::solana_program::program::invoke_signed(
        &ix,
        &[
            ctx.accounts.collection_mint.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
        ],
        &[seeds],
    )?;

    let coll_mint_key = ctx.accounts.collection_mint.key();
    let (expected_coll_meta, _) = metadata_pda(&coll_mint_key);
    let (expected_coll_edition, _) = master_edition_pda(&coll_mint_key);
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

    let (expected_coll_ata, _) = Pubkey::find_program_address(
        &[
            ctx.accounts.nft_authority.key().as_ref(),
            anchor_spl::token::ID.as_ref(),
            coll_mint_key.as_ref(),
        ],
        &anchor_spl::associated_token::ID,
    );
    require_keys_eq!(
        expected_coll_ata,
        ctx.accounts.collection_authority_ata.key(),
        UavError::NftMismatch
    );

    let auth_seeds: &[&[u8]] = &[b"nft_auth", uav_key.as_ref(), &[auth_bump]];

    if ctx.accounts.collection_authority_ata.data_is_empty() {
        let ix = create_associated_token_account_idempotent(
            ctx.accounts.authority.key,
            ctx.accounts.nft_authority.key,
            ctx.accounts.collection_mint.key,
            ctx.accounts.token_program.key,
        );
        invoke(
            &ix,
            &[
                ctx.accounts.authority.to_account_info(),
                ctx.accounts.collection_authority_ata.to_account_info(),
                ctx.accounts.nft_authority.to_account_info(),
                ctx.accounts.collection_mint.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
                ctx.accounts.token_program.to_account_info(),
                ctx.accounts.associated_token_program.to_account_info(),
            ],
        )?;
    }

    mint_one(
        &ctx.accounts.token_program,
        ctx.accounts.collection_mint.to_account_info(),
        ctx.accounts.collection_authority_ata.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        &[auth_seeds],
    )?;

    let coll_name = truncate_meta(&format!("{} Collection", ctx.accounts.uav.name), 32);
    let coll_symbol = truncate_meta("UAVC", 10);
    let coll_uri = truncate_meta(&ctx.accounts.uav.metadata_uri, 200);

    create_metadata_account_v3(
        ctx.accounts.collection_metadata.to_account_info(),
        ctx.accounts.collection_mint.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.authority.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.rent.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        &coll_name,
        &coll_symbol,
        &coll_uri,
        0u16,
        None,
        auth_seeds,
    )?;

    create_master_edition_v3(
        ctx.accounts.collection_master_edition.to_account_info(),
        ctx.accounts.collection_mint.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.nft_authority.to_account_info(),
        ctx.accounts.authority.to_account_info(),
        ctx.accounts.collection_metadata.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.rent.to_account_info(),
        ctx.accounts.token_metadata_program.to_account_info(),
        auth_seeds,
    )?;

    let cfg = &mut ctx.accounts.nft_config;
    cfg.uav = uav_key;
    cfg.collection_mint = ctx.accounts.collection_mint.key();
    cfg.authority_bump = auth_bump;
    cfg.transferable = false;
    cfg.marketplace_enabled = false;
    cfg.admin_can_transfer = true;
    cfg.minting_enabled = true;
    cfg.next_edition = 1;
    cfg.total_minted = 0;
    cfg.bump = ctx.bumps.nft_config;
    cfg.seller_fee_basis_points = 0;
    cfg.rule_set = if ctx.accounts.auth_rules.data_is_empty() {
        Pubkey::default()
    } else {
        ctx.accounts.auth_rules.key()
    };

    ctx.accounts.uav.nft_collection = cfg.collection_mint;
    ctx.accounts.uav.transferable_nft = false;

    emit!(UavNftConfigInitialized {
        uav: uav_key,
        collection_mint: cfg.collection_mint,
    });
    Ok(())
}

#[event]
pub struct UavNftConfigInitialized {
    pub uav: Pubkey,
    pub collection_mint: Pubkey,
}
