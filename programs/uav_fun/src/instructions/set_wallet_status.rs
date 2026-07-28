use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{Protocol, WalletGate};

#[derive(Accounts)]
pub struct SetWalletStatus<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    /// CHECK: target wallet being gated
    pub wallet: UncheckedAccount<'info>,

    #[account(
        init_if_needed,
        payer = authority,
        space = WalletGate::space(),
        seeds = [b"wallet", protocol.key().as_ref(), wallet.key().as_ref()],
        bump
    )]
    pub wallet_gate: Account<'info, WalletGate>,

    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<SetWalletStatus>,
    uav_banned: bool,
    claim_banned: bool,
    suspended_until: i64,
) -> Result<()> {
    crate::uav_msg!(
        "uav.fun::set_wallet_status uav_ban={} claim_ban={} until={}",
        uav_banned,
        claim_banned,
        suspended_until
    );
    let g = &mut ctx.accounts.wallet_gate;
    g.protocol = ctx.accounts.protocol.key();
    g.wallet = ctx.accounts.wallet.key();
    g.uav_banned = uav_banned;
    g.claim_banned = claim_banned;
    g.suspended_until = suspended_until.max(0);
    g.bump = ctx.bumps.wallet_gate;
    Ok(())
}
