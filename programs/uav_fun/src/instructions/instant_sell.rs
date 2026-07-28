use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{enforce_wallet_gate, Partnership, PartnershipStatus, Protocol, UavAccount};

#[derive(Accounts)]
#[instruction(partnership_index: u64)]
pub struct InstantSell<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,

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

    /// CHECK: vault
    #[account(
        mut,
        seeds = [b"vault", uav.key().as_ref()],
        bump = uav.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [
            b"partnership",
            uav.key().as_ref(),
            seller.key().as_ref(),
            &partnership_index.to_le_bytes()
        ],
        bump = partnership.bump,
        constraint = partnership.owner == seller.key() @ UavError::Unauthorized,
        constraint = partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive
    )]
    pub partnership: Box<Account<'info, Partnership>>,

    /// CHECK: optional WalletGate PDA — empty = allowed
    #[account(
        seeds = [b"wallet", protocol.key().as_ref(), seller.key().as_ref()],
        bump
    )]
    pub wallet_gate: UncheckedAccount<'info>,
}

pub fn handler(ctx: Context<InstantSell>, _partnership_index: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::instant_sell");
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), true, false)?;
    let clock = Clock::get()?;
    let uav = &ctx.accounts.uav;
    let p = &ctx.accounts.partnership;

    let elapsed = clock
        .unix_timestamp
        .checked_sub(p.bought_at)
        .ok_or(UavError::MathOverflow)?;
    require!(
        elapsed <= uav.instant_sell_window_secs as i64,
        UavError::InstantSellClosed
    );

    let payout = (p.entry_lamports as u128)
        .checked_mul(10_000u128 - uav.instant_sell_loss_bps as u128)
        .ok_or(UavError::MathOverflow)?
        .checked_div(10_000)
        .ok_or(UavError::MathOverflow)? as u64;

    require!(
        ctx.accounts.vault.lamports() >= payout,
        UavError::InsufficientVault
    );

    let slots = p.slots;
    let uav_key = uav.key();

    // pay seller
    **ctx.accounts.vault.try_borrow_mut_lamports()? -= payout;
    **ctx.accounts.seller.try_borrow_mut_lamports()? += payout;

    let uav = &mut ctx.accounts.uav;
    uav.slots_sold = uav.slots_sold.saturating_sub(slots);
    uav.total_sol_out = uav
        .total_sol_out
        .checked_add(payout)
        .ok_or(UavError::MathOverflow)?;

    let p = &mut ctx.accounts.partnership;
    p.status = PartnershipStatus::Sold;
    // NFT reclaim / burn is companion ix (Metaplex) — status Sold freezes rights on-chain
    p.nft_mint = Pubkey::default();

    emit!(InstantSold {
        uav: uav_key,
        seller: ctx.accounts.seller.key(),
        payout,
    });
    let _ = uav_key;
    Ok(())
}

#[event]
pub struct InstantSold {
    pub uav: Pubkey,
    pub seller: Pubkey,
    pub payout: u64,
}
