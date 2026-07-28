use anchor_lang::prelude::*;
use anchor_lang::system_program;
use crate::errors::UavError;
use crate::state::{enforce_holder_min, enforce_wallet_gate, Partnership, PartnershipStatus, Protocol, UavAccount};

#[derive(Accounts)]
pub struct BuyPartnership<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Account<'info, Protocol>,

    #[account(
        mut,
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump,
        constraint = uav.active @ UavError::UavUnavailable,
        constraint = uav.slots_sold < uav.max_slots @ UavError::UavUnavailable
    )]
    pub uav: Account<'info, UavAccount>,

    /// CHECK: vault PDA receives SOL
    #[account(
        mut,
        seeds = [b"vault", uav.key().as_ref()],
        bump = uav.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

    #[account(
        init_if_needed,
        payer = buyer,
        space = Partnership::space(),
        seeds = [b"partnership", uav.key().as_ref(), buyer.key().as_ref()],
        bump
    )]
    pub partnership: Account<'info, Partnership>,

    /// CHECK: optional WalletGate PDA — empty = allowed
    #[account(
        seeds = [b"wallet", protocol.key().as_ref(), buyer.key().as_ref()],
        bump
    )]
    pub wallet_gate: UncheckedAccount<'info>,

    /// CHECK: HolderPolicy PDA — empty = no min balance check
    #[account(
        seeds = [b"holder", protocol.key().as_ref()],
        bump
    )]
    pub holder_policy: UncheckedAccount<'info>,

    /// CHECK: RewardConfig PDA
    #[account(
        seeds = [b"rewards", protocol.key().as_ref()],
        bump
    )]
    pub reward_config: UncheckedAccount<'info>,

    /// CHECK: buyer $UAV ATA (may be empty → fails if min > 0)
    #[account(mut)]
    pub buyer_uav_ata: UncheckedAccount<'info>,

    pub token_program: Program<'info, anchor_spl::token::Token>,

    pub system_program: Program<'info, System>,
}

pub fn handler(ctx: Context<BuyPartnership>, slots: u8) -> Result<()> {
    msg!("uav.fun::buy_partnership slots={}", slots);
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), true, false)?;
    enforce_holder_min(
        &ctx.accounts.holder_policy.to_account_info(),
        &ctx.accounts.reward_config.to_account_info(),
        &ctx.accounts.buyer_uav_ata.to_account_info(),
        &ctx.accounts.buyer.key(),
    )?;
    require!(slots >= 1 && slots <= 10, UavError::InvalidSlots);
    let uav = &mut ctx.accounts.uav;
    let add = slots as u16;
    require!(
        uav.slots_sold.checked_add(add).unwrap_or(u16::MAX) <= uav.max_slots,
        UavError::UavUnavailable
    );

    let price = uav
        .price_lamports
        .checked_mul(slots as u64)
        .ok_or(UavError::MathOverflow)?;

    // Transfer SOL buyer → vault PDA
    system_program::transfer(
        CpiContext::new(
            ctx.accounts.system_program.to_account_info(),
            system_program::Transfer {
                from: ctx.accounts.buyer.to_account_info(),
                to: ctx.accounts.vault.to_account_info(),
            },
        ),
        price,
    )?;

    uav.slots_sold = uav.slots_sold.checked_add(add).ok_or(UavError::MathOverflow)?;
    uav.total_sol_in = uav
        .total_sol_in
        .checked_add(price)
        .ok_or(UavError::MathOverflow)?;

    let clock = Clock::get()?;
    let p = &mut ctx.accounts.partnership;
    if p.owner == Pubkey::default() {
        p.uav = uav.key();
        p.owner = ctx.accounts.buyer.key();
        p.slots = add;
        p.entry_lamports = price;
        p.status = PartnershipStatus::Active;
        p.nft_mint = Pubkey::default(); // filled when NFT mint ix added / companion
        p.bought_at = clock.unix_timestamp;
        p.last_claim_at = clock.unix_timestamp;
        p.bump = ctx.bumps.partnership;
    } else {
        require!(
            p.status == PartnershipStatus::Active,
            UavError::PartnershipNotActive
        );
        p.slots = p.slots.checked_add(add).ok_or(UavError::MathOverflow)?;
        p.entry_lamports = p
            .entry_lamports
            .checked_add(price)
            .ok_or(UavError::MathOverflow)?;
    }

    emit!(PartnershipBought {
        uav: uav.key(),
        buyer: ctx.accounts.buyer.key(),
        slots: add,
        lamports: price,
    });

    msg!("Partnership bought · slots={} lamports={}", add, price);
    Ok(())
}

#[event]
pub struct PartnershipBought {
    pub uav: Pubkey,
    pub buyer: Pubkey,
    pub slots: u16,
    pub lamports: u64,
}
