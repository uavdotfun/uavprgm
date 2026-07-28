use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::Protocol;

#[derive(Accounts)]
pub struct TransferAuthority<'info> {
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    /// CHECK: new treasury / admin authority
    pub new_authority: UncheckedAccount<'info>,
}

pub fn handler(ctx: Context<TransferAuthority>) -> Result<()> {
    crate::uav_msg!("uav.fun::transfer_authority");
    ctx.accounts.protocol.authority = ctx.accounts.new_authority.key();
    crate::uav_msg!("authority → {}", ctx.accounts.protocol.authority);
    Ok(())
}
