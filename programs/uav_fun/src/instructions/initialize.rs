use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::Protocol;

#[derive(Accounts)]
#[instruction(protocol_name: String)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = Protocol::space(protocol_name.len().min(Protocol::MAX_NAME)),
        seeds = [b"protocol"],
        bump
    )]
    pub protocol: Account<'info, Protocol>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<Initialize>, protocol_name: String) -> Result<()> {
    crate::uav_msg!("uav.fun::initialize");
    require!(
        protocol_name.len() <= Protocol::MAX_NAME,
        UavError::StringTooLong
    );
    let p = &mut ctx.accounts.protocol;
    p.authority = ctx.accounts.authority.key();
    p.paused = false;
    p.uav_count = 0;
    p.name = protocol_name;
    p.bump = ctx.bumps.protocol;
    crate::uav_msg!("uav.fun protocol initialized · authority={}", p.authority);
    Ok(())
}
