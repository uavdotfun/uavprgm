use anchor_lang::prelude::*;
use anchor_lang::system_program::{create_account, CreateAccount};
use crate::errors::UavError;
use crate::state::{Protocol, UavAccount};

#[derive(Accounts)]
#[instruction(uav_id: String)]
pub struct CreateUav<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        init,
        payer = authority,
        space = UavAccount::space(),
        seeds = [b"uav", protocol.key().as_ref(), uav_id.as_bytes()],
        bump
    )]
    pub uav: Account<'info, UavAccount>,

    /// CHECK: SOL vault PDA — created below
    #[account(
        mut,
        seeds = [b"vault", uav.key().as_ref()],
        bump
    )]
    pub vault: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<CreateUav>,
    uav_id: String,
    name: String,
    price_lamports: u64,
    max_slots: u16,
    metadata_uri: String,
) -> Result<()> {
    crate::uav_msg!("uav.fun::create_uav id={}", uav_id);
    require!(uav_id.len() <= UavAccount::MAX_ID, UavError::StringTooLong);
    require!(name.len() <= UavAccount::MAX_NAME, UavError::StringTooLong);
    require!(metadata_uri.len() <= UavAccount::MAX_URI, UavError::StringTooLong);
    require!(max_slots > 0, UavError::InvalidSlots);

    // Create empty system-owned vault PDA (holds SOL)
    let uav_key = ctx.accounts.uav.key();
    let vault_bump = ctx.bumps.vault;
    let rent = Rent::get()?.minimum_balance(0);
    let seeds: &[&[u8]] = &[b"vault", uav_key.as_ref(), &[vault_bump]];
    // Program-owned vault so claim/sell/split can move lamports directly.
    create_account(
        CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            CreateAccount {
                from: ctx.accounts.authority.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
            },
            &[seeds],
        ),
        rent,
        0,
        &crate::ID,
    )?;

    let uav = &mut ctx.accounts.uav;
    uav.protocol = ctx.accounts.protocol.key();
    uav.uav_id = uav_id;
    uav.name = name;
    uav.metadata_uri = metadata_uri;
    uav.price_lamports = price_lamports;
    uav.max_slots = max_slots;
    uav.slots_sold = 0;
    uav.vault_bump = vault_bump;
    uav.bump = ctx.bumps.uav;
    uav.claim_open = false;
    uav.transferable_nft = false;
    uav.instant_sell_loss_bps = 2500;
    uav.instant_sell_window_secs = 3600;
    uav.nft_collection = Pubkey::default();
    uav.total_sol_in = 0;
    uav.total_sol_out = 0;
    uav.active = true;

    ctx.accounts.protocol.uav_count = ctx
        .accounts
        .protocol
        .uav_count
        .checked_add(1)
        .ok_or(UavError::MathOverflow)?;

    crate::uav_msg!(
        "UAV created · id={} price={} max={}",
        uav.uav_id,
        price_lamports,
        max_slots
    );
    Ok(())
}
