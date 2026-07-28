use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{Protocol, UavAccount, UavRewardRates};

#[derive(Accounts)]
pub struct SetUavDailyRewards<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump,
        has_one = protocol
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(
        init_if_needed,
        payer = authority,
        space = UavRewardRates::space(),
        seeds = [b"rates", uav.key().as_ref()],
        bump
    )]
    pub reward_rates: Account<'info, UavRewardRates>,

    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<SetUavDailyRewards>,
    daily_sol_lamports: u64,
    daily_uav_raw: u64,
) -> Result<()> {
    crate::uav_msg!(
        "uav.fun::set_uav_daily_rewards sol_per_day={} uav_raw_per_day={}",
        daily_sol_lamports,
        daily_uav_raw
    );
    let r = &mut ctx.accounts.reward_rates;
    r.uav = ctx.accounts.uav.key();
    r.daily_sol_lamports = daily_sol_lamports;
    r.daily_uav_raw = daily_uav_raw;
    r.bump = ctx.bumps.reward_rates;
    Ok(())
}
