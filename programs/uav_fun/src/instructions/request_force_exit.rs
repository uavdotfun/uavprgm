use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{enforce_wallet_gate, Partnership, PartnershipStatus, Protocol, UavAccount};

#[derive(Accounts)]
#[instruction(partnership_index: u64)]
pub struct RequestForceExit<'info> {
    pub partner: Signer<'info>,

    #[account(seeds = [b"protocol"], bump = protocol.bump)]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    #[account(
        mut,
        seeds = [
            b"partnership",
            uav.key().as_ref(),
            partner.key().as_ref(),
            &partnership_index.to_le_bytes()
        ],
        bump = partnership.bump,
        constraint = partnership.owner == partner.key() @ UavError::Unauthorized,
        constraint = partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive
    )]
    pub partnership: Box<Account<'info, Partnership>>,

    /// CHECK: optional WalletGate PDA — empty = allowed
    #[account(
        seeds = [b"wallet", protocol.key().as_ref(), partner.key().as_ref()],
        bump
    )]
    pub wallet_gate: UncheckedAccount<'info>,
}

pub fn handler(ctx: Context<RequestForceExit>, _partnership_index: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::request_force_exit");
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), true, false)?;
    let p = &mut ctx.accounts.partnership;
    require!(
        p.status == PartnershipStatus::Active,
        UavError::ExitAlreadyPending
    );
    p.status = PartnershipStatus::PendingExit;
    emit!(ForceExitRequested {
        uav: ctx.accounts.uav.key(),
        partner: ctx.accounts.partner.key(),
    });
    Ok(())
}

#[event]
pub struct ForceExitRequested {
    pub uav: Pubkey,
    pub partner: Pubkey,
}
