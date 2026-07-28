use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{Partnership, PartnershipStatus, Protocol, UavAccount};

#[derive(Accounts)]
#[instruction(partnership_index: u64)]
pub struct ResolveForceExit<'info> {
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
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

    /// CHECK: partner wallet receiving offer on accept
    #[account(mut)]
    pub partner_wallet: UncheckedAccount<'info>,

    #[account(
        mut,
        seeds = [
            b"partnership",
            uav.key().as_ref(),
            partner_wallet.key().as_ref(),
            &partnership_index.to_le_bytes()
        ],
        bump = partnership.bump,
        constraint = partnership.status == PartnershipStatus::PendingExit @ UavError::InvalidExitState
    )]
    pub partnership: Box<Account<'info, Partnership>>,
}

pub fn handler(ctx: Context<ResolveForceExit>, _partnership_index: u64, accept: bool, offer_lamports: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::resolve_force_exit accept={}", accept);
    if !accept {
        ctx.accounts.partnership.status = PartnershipStatus::Active;
        emit!(ForceExitResolved {
            uav: ctx.accounts.uav.key(),
            partner: ctx.accounts.partner_wallet.key(),
            accepted: false,
            offer_lamports: 0,
        });
        return Ok(());
    }

    require!(
        ctx.accounts.vault.lamports() >= offer_lamports,
        UavError::InsufficientVault
    );

    let slots = ctx.accounts.partnership.slots;
    if offer_lamports > 0 {
        **ctx.accounts.vault.try_borrow_mut_lamports()? -= offer_lamports;
        **ctx.accounts.partner_wallet.try_borrow_mut_lamports()? += offer_lamports;
    }

    ctx.accounts.uav.slots_sold = ctx.accounts.uav.slots_sold.saturating_sub(slots);
    ctx.accounts.uav.total_sol_out = ctx
        .accounts
        .uav
        .total_sol_out
        .checked_add(offer_lamports)
        .ok_or(UavError::MathOverflow)?;
    ctx.accounts.partnership.status = PartnershipStatus::Sold;
    ctx.accounts.partnership.nft_mint = Pubkey::default();

    emit!(ForceExitResolved {
        uav: ctx.accounts.uav.key(),
        partner: ctx.accounts.partner_wallet.key(),
        accepted: true,
        offer_lamports,
    });
    Ok(())
}

#[event]
pub struct ForceExitResolved {
    pub uav: Pubkey,
    pub partner: Pubkey,
    pub accepted: bool,
    pub offer_lamports: u64,
}
