use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{Mint, Token, TokenAccount};
use crate::errors::UavError;
use crate::state::{Protocol, RewardConfig};

#[derive(Accounts)]
pub struct SetRewardMint<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    pub mint: Account<'info, Mint>,

    #[account(
        init_if_needed,
        payer = authority,
        space = RewardConfig::space(),
        seeds = [b"rewards", protocol.key().as_ref()],
        bump
    )]
    pub reward_config: Account<'info, RewardConfig>,

    /// CHECK: PDA that owns the token vault ATA
    #[account(
        seeds = [b"reward_authority", protocol.key().as_ref()],
        bump
    )]
    pub reward_authority: UncheckedAccount<'info>,

    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = mint,
        associated_token::authority = reward_authority
    )]
    pub token_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<SetRewardMint>) -> Result<()> {
    crate::uav_msg!("uav.fun::set_reward_mint");
    let cfg = &mut ctx.accounts.reward_config;
    cfg.protocol = ctx.accounts.protocol.key();
    cfg.mint = ctx.accounts.mint.key();
    cfg.decimals = ctx.accounts.mint.decimals;
    cfg.bump = ctx.bumps.reward_config;
    cfg.authority_bump = ctx.bumps.reward_authority;
    crate::uav_msg!(
        "reward mint set · mint={} decimals={}",
        cfg.mint,
        cfg.decimals
    );
    Ok(())
}
