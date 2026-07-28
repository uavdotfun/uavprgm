use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{Protocol, UavAccount};

#[derive(Accounts)]
pub struct UpdateUav<'info> {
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
        bump = uav.bump,
        has_one = protocol
    )]
    pub uav: Account<'info, UavAccount>,
}

pub fn handler(
    ctx: Context<UpdateUav>,
    price_lamports: Option<u64>,
    max_slots: Option<u16>,
    metadata_uri: Option<String>,
    claim_open: Option<bool>,
    transferable_nft: Option<bool>,
) -> Result<()> {
    crate::uav_msg!("uav.fun::update_uav");
    let uav = &mut ctx.accounts.uav;
    if let Some(p) = price_lamports {
        uav.price_lamports = p;
    }
    if let Some(m) = max_slots {
        require!(m >= uav.slots_sold, UavError::InvalidSlots);
        uav.max_slots = m;
    }
    if let Some(uri) = metadata_uri {
        require!(uri.len() <= UavAccount::MAX_URI, UavError::StringTooLong);
        uav.metadata_uri = uri;
    }
    if let Some(c) = claim_open {
        uav.claim_open = c;
    }
    if let Some(t) = transferable_nft {
        uav.transferable_nft = t;
    }
    Ok(())
}
