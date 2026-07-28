use anchor_lang::prelude::*;
use crate::errors::UavError;
use crate::state::{Protocol, UavAccount, UavNftConfig};

#[derive(Accounts)]
pub struct SetNftPolicy<'info> {
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        seeds::program = uav_core::ID,
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        mut,
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID,
        bump = uav.bump,
        has_one = protocol
    )]
    pub uav: Account<'info, UavAccount>,

    #[account(
        mut,
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump = nft_config.bump,
        has_one = uav
    )]
    pub nft_config: Account<'info, UavNftConfig>,
}

pub fn handler(
    ctx: Context<SetNftPolicy>,
    transferable: Option<bool>,
    marketplace_enabled: Option<bool>,
    admin_can_transfer: Option<bool>,
    minting_enabled: Option<bool>,
    seller_fee_basis_points: Option<u16>,
) -> Result<()> {
    msg!("uav.fun::set_nft_policy");
    let cfg = &mut ctx.accounts.nft_config;
    if let Some(t) = transferable {
        cfg.transferable = t;
        ctx.accounts.uav.transferable_nft = t;
    }
    if let Some(m) = marketplace_enabled {
        cfg.marketplace_enabled = m;
    }
    if let Some(a) = admin_can_transfer {
        cfg.admin_can_transfer = a;
    }
    if let Some(e) = minting_enabled {
        cfg.minting_enabled = e;
    }
    if let Some(bps) = seller_fee_basis_points {
        require!(bps <= 10_000, UavError::InvalidSlots);
        cfg.seller_fee_basis_points = bps;
    }
    emit!(NftPolicyUpdated {
        uav: ctx.accounts.uav.key(),
        transferable: cfg.transferable,
        marketplace_enabled: cfg.marketplace_enabled,
        admin_can_transfer: cfg.admin_can_transfer,
        minting_enabled: cfg.minting_enabled,
        seller_fee_basis_points: cfg.seller_fee_basis_points,
    });
    Ok(())
}

/// Grow legacy nft_cfg accounts that predate seller_fee_basis_points.
#[derive(Accounts)]
pub struct MigrateNftConfig<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        seeds::program = uav_core::ID,
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        seeds::program = uav_core::ID,
        bump = uav.bump,
        has_one = protocol
    )]
    pub uav: Account<'info, UavAccount>,

    /// CHECK: may be legacy size; grown + zero-padded in handler
    #[account(
        mut,
        seeds = [b"nft_cfg", uav.key().as_ref()],
        bump,
    )]
    pub nft_config: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

pub fn handler_migrate(ctx: Context<MigrateNftConfig>) -> Result<()> {
    msg!("uav.fun::migrate_nft_config");
    let info = ctx.accounts.nft_config.to_account_info();
    let target = UavNftConfig::space();
    let current = info.data_len();
    require!(current >= UavNftConfig::LEGACY_SPACE, UavError::NftMismatch);
    if current >= UavNftConfig::space() {
        return Ok(());
    }

    let rent = Rent::get()?;
    let need = rent.minimum_balance(target);
    let have = info.lamports();
    if need > have {
        let top_up = need.saturating_sub(have);
        anchor_lang::system_program::transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                anchor_lang::system_program::Transfer {
                    from: ctx.accounts.authority.to_account_info(),
                    to: info.clone(),
                },
            ),
            top_up,
        )?;
    }
    info.resize(target)?;
    // newly allocated bytes are zero → seller_fee_basis_points = 0
    Ok(())
}

#[event]
pub struct NftPolicyUpdated {
    pub uav: Pubkey,
    pub transferable: bool,
    pub marketplace_enabled: bool,
    pub admin_can_transfer: bool,
    pub minting_enabled: bool,
    pub seller_fee_basis_points: u16,
}
