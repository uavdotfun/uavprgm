use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{Protocol, UavAccount};

#[derive(Accounts)]
pub struct DistributeSplit<'info> {
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        mut,
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump
    )]
    pub uav: Account<'info, UavAccount>,

    /// CHECK: vault
    #[account(
        mut,
        seeds = [b"vault", uav.key().as_ref()],
        bump = uav.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

    /// CHECK: split recipient (configured in admin)
    #[account(mut)]
    pub recipient: UncheckedAccount<'info>,
}

pub fn handler(ctx: Context<DistributeSplit>, amount_lamports: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::distribute_split lamports={}", amount_lamports);
    require!(amount_lamports > 0, UavError::InvalidSlots);
    require!(
        ctx.accounts.vault.lamports() >= amount_lamports,
        UavError::InsufficientVault
    );

    **ctx.accounts.vault.try_borrow_mut_lamports()? -= amount_lamports;
    **ctx.accounts.recipient.try_borrow_mut_lamports()? += amount_lamports;

    ctx.accounts.uav.total_sol_out = ctx
        .accounts
        .uav
        .total_sol_out
        .checked_add(amount_lamports)
        .ok_or(UavError::MathOverflow)?;

    emit!(SplitPaid {
        uav: ctx.accounts.uav.key(),
        recipient: ctx.accounts.recipient.key(),
        amount: amount_lamports,
    });
    Ok(())
}

#[event]
pub struct SplitPaid {
    pub uav: Pubkey,
    pub recipient: Pubkey,
    pub amount: u64,
}
