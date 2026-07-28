use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::Protocol;

#[derive(Accounts)]
pub struct SetPaused<'info> {
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,
}

pub fn handler(ctx: Context<SetPaused>, paused: bool) -> Result<()> {
    crate::uav_msg!("uav.fun::set_paused paused={}", paused);
    ctx.accounts.protocol.paused = paused;
    crate::uav_msg!("protocol paused={}", paused);
    Ok(())
}
