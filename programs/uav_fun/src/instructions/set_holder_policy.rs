use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{HolderPolicy, Protocol};

#[derive(Accounts)]
pub struct SetHolderPolicy<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        init_if_needed,
        payer = authority,
        space = HolderPolicy::space(),
        seeds = [b"holder", protocol.key().as_ref()],
        bump
    )]
    pub holder_policy: Box<Account<'info, HolderPolicy>>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<SetHolderPolicy>, min_uav_raw: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::set_holder_policy min={}", min_uav_raw);
    let p = &mut ctx.accounts.holder_policy;
    p.protocol = ctx.accounts.protocol.key();
    p.min_uav_raw = min_uav_raw;
    p.bump = ctx.bumps.holder_policy;
    Ok(())
}
