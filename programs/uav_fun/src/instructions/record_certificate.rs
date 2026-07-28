use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{CertificateRecord, Partnership, PartnershipStatus, Protocol, UavAccount};

#[derive(Accounts)]
#[instruction(partnership_index: u64, cert_id: String)]
pub struct RecordCertificate<'info> {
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
        bump = uav.bump
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    /// CHECK: certificate owner wallet
    pub owner: UncheckedAccount<'info>,

    #[account(
        seeds = [
            b"partnership",
            uav.key().as_ref(),
            owner.key().as_ref(),
            &partnership_index.to_le_bytes()
        ],
        bump = partnership.bump,
        constraint = partnership.status == PartnershipStatus::Active @ UavError::PartnershipNotActive
    )]
    pub partnership: Box<Account<'info, Partnership>>,

    #[account(
        init,
        payer = authority,
        space = CertificateRecord::space(),
        seeds = [b"cert", uav.key().as_ref(), cert_id.as_bytes()],
        bump
    )]
    pub certificate: Account<'info, CertificateRecord>,

    pub system_program: Program<'info, System>,
}

pub fn handler(
    ctx: Context<RecordCertificate>,
    _partnership_index: u64,
    cert_id: String,
    cert_hash: [u8; 32],
) -> Result<()> {
    crate::uav_msg!("uav.fun::record_certificate id={}", cert_id);
    require!(cert_id.len() <= CertificateRecord::MAX_ID, UavError::StringTooLong);
    let c = &mut ctx.accounts.certificate;
    c.uav = ctx.accounts.uav.key();
    c.owner = ctx.accounts.owner.key();
    c.cert_id = cert_id.clone();
    c.cert_hash = cert_hash;
    c.recorded_at = Clock::get()?.unix_timestamp;
    c.bump = ctx.bumps.certificate;

    emit!(CertificateAnchored {
        uav: c.uav,
        owner: c.owner,
        cert_id,
        cert_hash,
    });
    Ok(())
}

#[event]
pub struct CertificateAnchored {
    pub uav: Pubkey,
    pub owner: Pubkey,
    pub cert_id: String,
    pub cert_hash: [u8; 32],
}
