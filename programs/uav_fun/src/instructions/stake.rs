//! Append-only $UAV staking — Token + Token-2022 via token_interface.
use anchor_lang::prelude::*;
use anchor_lang::system_program::{create_account, transfer, CreateAccount, Transfer as SysTransfer};
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{
    transfer_checked, Mint, TokenAccount, TokenInterface, TransferChecked,
};
use crate::errors::UavError;
use crate::state::{
    enforce_wallet_gate, Protocol, StakeIndex, StakePosition, StakeStatus, StakeTier,
    STAKE_PENALTY_BANDS,
};

// ── create_stake_tier ──────────────────────────────────────────────────────

#[derive(Accounts)]
#[instruction(tier_id: String)]
pub struct CreateStakeTier<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        init,
        payer = authority,
        space = StakeTier::space(),
        seeds = [b"stake_tier", protocol.key().as_ref(), tier_id.as_bytes()],
        bump
    )]
    pub tier: Box<Account<'info, StakeTier>>,

    /// CHECK: PDA authority for stake vault ATA
    #[account(
        seeds = [b"svault", tier.key().as_ref()],
        bump
    )]
    pub stake_vault_authority: UncheckedAccount<'info>,

    #[account(
        init,
        payer = authority,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = stake_vault_authority
    )]
    pub stake_vault: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: reward vault PDA (holds SOL + signs reward UAV ATA)
    #[account(
        mut,
        seeds = [b"sreward", tier.key().as_ref()],
        bump
    )]
    pub reward_vault: UncheckedAccount<'info>,

    #[account(
        init,
        payer = authority,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = reward_vault
    )]
    pub reward_uav_vault: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

pub fn handler_create(
    ctx: Context<CreateStakeTier>,
    tier_id: String,
    name: String,
    linked_uav_id: String,
    lock_secs: u32,
    max_total: u64,
    min_stake: u64,
    max_stake_per_position: u64,
    daily_uav_per_m: u64,
    daily_sol_per_m: u64,
    early_unstake_allowed: bool,
    penalty_until_secs: [u32; STAKE_PENALTY_BANDS],
    penalty_bps: [u16; STAKE_PENALTY_BANDS],
    penalty_band_count: u8,
) -> Result<()> {
    crate::uav_msg!("uav.fun::create_stake_tier id={} name={}", tier_id, name);
    require!(tier_id.len() <= StakeTier::MAX_ID, UavError::StringTooLong);
    require!(name.len() <= StakeTier::MAX_NAME, UavError::StringTooLong);
    require!(
        linked_uav_id.len() <= StakeTier::MAX_UAV_ID,
        UavError::StringTooLong
    );
    require!(lock_secs > 0, UavError::InvalidStakeAmount);
    require!(min_stake > 0, UavError::InvalidStakeAmount);
    require!(
        penalty_band_count as usize <= STAKE_PENALTY_BANDS,
        UavError::InvalidPenaltyBands
    );
    for i in 0..penalty_band_count as usize {
        require!(penalty_bps[i] <= 10_000, UavError::InvalidPenaltyBands);
        if i > 0 {
            require!(
                penalty_until_secs[i] == 0
                    || penalty_until_secs[i] >= penalty_until_secs[i - 1],
                UavError::InvalidPenaltyBands
            );
        }
    }

    let tier_key = ctx.accounts.tier.key();
    let reward_bump = ctx.bumps.reward_vault;
    let rent = Rent::get()?.minimum_balance(0);
    let seeds: &[&[u8]] = &[b"sreward", tier_key.as_ref(), &[reward_bump]];
    create_account(
        CpiContext::new_with_signer(
            ctx.accounts.system_program.to_account_info(),
            CreateAccount {
                from: ctx.accounts.authority.to_account_info(),
                to: ctx.accounts.reward_vault.to_account_info(),
            },
            &[seeds],
        ),
        rent,
        0,
        &crate::ID,
    )?;

    let tier = &mut ctx.accounts.tier;
    tier.protocol = ctx.accounts.protocol.key();
    tier.tier_id = tier_id;
    tier.name = name;
    tier.linked_uav_id = linked_uav_id;
    tier.mint = ctx.accounts.mint.key();
    tier.lock_secs = lock_secs;
    tier.max_total = max_total;
    tier.total_staked = 0;
    tier.min_stake = min_stake;
    tier.max_stake_per_position = max_stake_per_position;
    tier.daily_uav_per_m = daily_uav_per_m;
    tier.daily_sol_per_m = daily_sol_per_m;
    tier.accepting_stakes = true;
    tier.early_unstake_allowed = early_unstake_allowed;
    tier.penalty_band_count = penalty_band_count;
    tier.penalty_until_secs = penalty_until_secs;
    tier.penalty_bps = penalty_bps;
    tier.stake_vault_bump = ctx.bumps.stake_vault_authority;
    tier.reward_vault_bump = reward_bump;
    tier.bump = ctx.bumps.tier;
    tier.active = true;
    Ok(())
}

// ── update_stake_tier ──────────────────────────────────────────────────────

#[derive(Accounts)]
pub struct UpdateStakeTier<'info> {
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        mut,
        seeds = [b"stake_tier", protocol.key().as_ref(), tier.tier_id.as_bytes()],
        bump = tier.bump,
        constraint = tier.protocol == protocol.key() @ UavError::Unauthorized
    )]
    pub tier: Box<Account<'info, StakeTier>>,
}

pub fn handler_update(
    ctx: Context<UpdateStakeTier>,
    name: Option<String>,
    linked_uav_id: Option<String>,
    lock_secs: Option<u32>,
    max_total: Option<u64>,
    min_stake: Option<u64>,
    max_stake_per_position: Option<u64>,
    daily_uav_per_m: Option<u64>,
    daily_sol_per_m: Option<u64>,
    accepting_stakes: Option<bool>,
    early_unstake_allowed: Option<bool>,
    penalty_until_secs: Option<[u32; STAKE_PENALTY_BANDS]>,
    penalty_bps: Option<[u16; STAKE_PENALTY_BANDS]>,
    penalty_band_count: Option<u8>,
    active: Option<bool>,
) -> Result<()> {
    let tier = &mut ctx.accounts.tier;
    if let Some(v) = name {
        require!(v.len() <= StakeTier::MAX_NAME, UavError::StringTooLong);
        tier.name = v;
    }
    if let Some(v) = linked_uav_id {
        require!(v.len() <= StakeTier::MAX_UAV_ID, UavError::StringTooLong);
        tier.linked_uav_id = v;
    }
    if let Some(v) = lock_secs {
        require!(v > 0, UavError::InvalidStakeAmount);
        tier.lock_secs = v;
    }
    if let Some(v) = max_total {
        tier.max_total = v;
    }
    if let Some(v) = min_stake {
        require!(v > 0, UavError::InvalidStakeAmount);
        tier.min_stake = v;
    }
    if let Some(v) = max_stake_per_position {
        tier.max_stake_per_position = v;
    }
    // Rates are frozen once any capital is staked — changing them would rewrite past accrual.
    // Same value is allowed (client often re-sends current rates).
    if let Some(v) = daily_uav_per_m {
        if v != tier.daily_uav_per_m {
            require!(tier.total_staked == 0, UavError::StakeRatesFrozen);
            tier.daily_uav_per_m = v;
        }
    }
    if let Some(v) = daily_sol_per_m {
        if v != tier.daily_sol_per_m {
            require!(tier.total_staked == 0, UavError::StakeRatesFrozen);
            tier.daily_sol_per_m = v;
        }
    }
    if let Some(v) = accepting_stakes {
        tier.accepting_stakes = v;
    }
    if let Some(v) = early_unstake_allowed {
        tier.early_unstake_allowed = v;
    }
    if let Some(v) = penalty_band_count {
        require!(v as usize <= STAKE_PENALTY_BANDS, UavError::InvalidPenaltyBands);
        tier.penalty_band_count = v;
    }
    if let Some(v) = penalty_until_secs {
        let n = tier.penalty_band_count as usize;
        for i in 1..n {
            require!(
                v[i] == 0 || v[i] >= v[i - 1],
                UavError::InvalidPenaltyBands
            );
        }
        tier.penalty_until_secs = v;
    }
    if let Some(v) = penalty_bps {
        for i in 0..tier.penalty_band_count as usize {
            require!(v[i] <= 10_000, UavError::InvalidPenaltyBands);
        }
        tier.penalty_bps = v;
    }
    // If only band_count grew, validate newly-active bps against the stored array.
    for i in 0..tier.penalty_band_count as usize {
        require!(
            tier.penalty_bps[i] <= 10_000,
            UavError::InvalidPenaltyBands
        );
    }
    if let Some(v) = active {
        tier.active = v;
    }
    crate::uav_msg!("uav.fun::update_stake_tier name={}", tier.name);
    Ok(())
}

// ── fund_stake_rewards ─────────────────────────────────────────────────────

#[derive(Accounts)]
pub struct FundStakeRewards<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        has_one = authority @ UavError::Unauthorized
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        seeds = [b"stake_tier", protocol.key().as_ref(), tier.tier_id.as_bytes()],
        bump = tier.bump
    )]
    pub tier: Box<Account<'info, StakeTier>>,

    /// CHECK: reward vault PDA
    #[account(
        mut,
        seeds = [b"sreward", tier.key().as_ref()],
        bump = tier.reward_vault_bump
    )]
    pub reward_vault: UncheckedAccount<'info>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = reward_vault
    )]
    pub reward_uav_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        constraint = authority_uav_ata.mint == tier.mint @ UavError::NftMismatch,
        constraint = authority_uav_ata.owner == authority.key() @ UavError::Unauthorized
    )]
    pub authority_uav_ata: InterfaceAccount<'info, TokenAccount>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler_fund(
    ctx: Context<FundStakeRewards>,
    uav_amount: u64,
    sol_lamports: u64,
) -> Result<()> {
    crate::uav_msg!(
        "uav.fun::fund_stake_rewards tier={} uav={} sol={}",
        ctx.accounts.tier.name,
        uav_amount,
        sol_lamports
    );
    require!(
        uav_amount > 0 || sol_lamports > 0,
        UavError::InvalidStakeAmount
    );
    require!(
        ctx.accounts.mint.key() == ctx.accounts.tier.mint,
        UavError::NftMismatch
    );

    if sol_lamports > 0 {
        transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                SysTransfer {
                    from: ctx.accounts.authority.to_account_info(),
                    to: ctx.accounts.reward_vault.to_account_info(),
                },
            ),
            sol_lamports,
        )?;
    }

    if uav_amount > 0 {
        transfer_checked(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.authority_uav_ata.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.reward_uav_vault.to_account_info(),
                    authority: ctx.accounts.authority.to_account_info(),
                },
            ),
            uav_amount,
            ctx.accounts.mint.decimals,
        )?;
    }
    Ok(())
}

// ── stake ──────────────────────────────────────────────────────────────────

#[derive(Accounts)]
#[instruction(amount: u64, stake_index: u64)]
pub struct Stake<'info> {
    #[account(mut)]
    pub staker: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        mut,
        seeds = [b"stake_tier", protocol.key().as_ref(), tier.tier_id.as_bytes()],
        bump = tier.bump,
        constraint = tier.active @ UavError::UavUnavailable,
        constraint = tier.accepting_stakes @ UavError::StakingClosed
    )]
    pub tier: Box<Account<'info, StakeTier>>,

    #[account(
        init_if_needed,
        payer = staker,
        space = StakeIndex::space(),
        seeds = [b"sidx", tier.key().as_ref(), staker.key().as_ref()],
        bump
    )]
    pub stake_index_acc: Box<Account<'info, StakeIndex>>,

    #[account(
        init,
        payer = staker,
        space = StakePosition::space(),
        seeds = [
            b"spos",
            tier.key().as_ref(),
            staker.key().as_ref(),
            &stake_index.to_le_bytes()
        ],
        bump
    )]
    pub position: Box<Account<'info, StakePosition>>,

    /// CHECK: stake vault authority PDA
    #[account(
        seeds = [b"svault", tier.key().as_ref()],
        bump = tier.stake_vault_bump
    )]
    pub stake_vault_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = stake_vault_authority
    )]
    pub stake_vault: InterfaceAccount<'info, TokenAccount>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        constraint = staker_ata.mint == tier.mint @ UavError::NftMismatch,
        constraint = staker_ata.owner == staker.key() @ UavError::Unauthorized
    )]
    pub staker_ata: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: optional WalletGate
    #[account(
        seeds = [b"wallet", protocol.key().as_ref(), staker.key().as_ref()],
        bump
    )]
    pub wallet_gate: UncheckedAccount<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler_stake(ctx: Context<Stake>, amount: u64, stake_index: u64) -> Result<()> {
    crate::uav_msg!(
        "uav.fun::stake tier={} amount={} idx={}",
        ctx.accounts.tier.name,
        amount,
        stake_index
    );
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), true, false)?;

    let tier = &mut ctx.accounts.tier;
    require!(ctx.accounts.mint.key() == tier.mint, UavError::NftMismatch);
    require!(amount >= tier.min_stake, UavError::InvalidStakeAmount);
    if tier.max_stake_per_position > 0 {
        require!(
            amount <= tier.max_stake_per_position,
            UavError::InvalidStakeAmount
        );
    }
    if tier.max_total > 0 {
        let next_total = tier
            .total_staked
            .checked_add(amount)
            .ok_or(UavError::MathOverflow)?;
        require!(next_total <= tier.max_total, UavError::StakeCapacity);
    }

    let idx = &mut ctx.accounts.stake_index_acc;
    if idx.next == 0 && idx.tier == Pubkey::default() {
        idx.tier = tier.key();
        idx.owner = ctx.accounts.staker.key();
        idx.bump = ctx.bumps.stake_index_acc;
    }
    require!(stake_index == idx.next, UavError::BadPartnershipIndex);

    transfer_checked(
        CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            TransferChecked {
                from: ctx.accounts.staker_ata.to_account_info(),
                mint: ctx.accounts.mint.to_account_info(),
                to: ctx.accounts.stake_vault.to_account_info(),
                authority: ctx.accounts.staker.to_account_info(),
            },
        ),
        amount,
        ctx.accounts.mint.decimals,
    )?;

    let now = Clock::get()?.unix_timestamp;
    let unlock_at = now
        .checked_add(tier.lock_secs as i64)
        .ok_or(UavError::MathOverflow)?;

    let pos = &mut ctx.accounts.position;
    pos.tier = tier.key();
    pos.owner = ctx.accounts.staker.key();
    pos.index = stake_index;
    pos.amount = amount;
    pos.started_at = now;
    pos.unlock_at = unlock_at;
    pos.last_claim_at = now;
    pos.claimed_uav = 0;
    pos.claimed_sol = 0;
    pos.status = StakeStatus::Active;
    pos.bump = ctx.bumps.position;

    idx.next = idx.next.checked_add(1).ok_or(UavError::MathOverflow)?;
    tier.total_staked = tier
        .total_staked
        .checked_add(amount)
        .ok_or(UavError::MathOverflow)?;
    Ok(())
}

// ── claim_stake_rewards ────────────────────────────────────────────────────

#[derive(Accounts)]
#[instruction(stake_index: u64)]
pub struct ClaimStakeRewards<'info> {
    #[account(mut)]
    pub staker: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        seeds = [b"stake_tier", protocol.key().as_ref(), tier.tier_id.as_bytes()],
        bump = tier.bump
    )]
    pub tier: Box<Account<'info, StakeTier>>,

    #[account(
        mut,
        seeds = [
            b"spos",
            tier.key().as_ref(),
            staker.key().as_ref(),
            &stake_index.to_le_bytes()
        ],
        bump = position.bump,
        constraint = position.owner == staker.key() @ UavError::Unauthorized,
        constraint = position.status == StakeStatus::Active @ UavError::StakeNotActive
    )]
    pub position: Box<Account<'info, StakePosition>>,

    /// CHECK: reward vault
    #[account(
        mut,
        seeds = [b"sreward", tier.key().as_ref()],
        bump = tier.reward_vault_bump
    )]
    pub reward_vault: UncheckedAccount<'info>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = reward_vault
    )]
    pub reward_uav_vault: InterfaceAccount<'info, TokenAccount>,

    #[account(
        mut,
        constraint = staker_ata.mint == tier.mint @ UavError::NftMismatch,
        constraint = staker_ata.owner == staker.key() @ UavError::Unauthorized
    )]
    pub staker_ata: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: optional WalletGate
    #[account(
        seeds = [b"wallet", protocol.key().as_ref(), staker.key().as_ref()],
        bump
    )]
    pub wallet_gate: UncheckedAccount<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler_claim_stake(
    ctx: Context<ClaimStakeRewards>,
    _stake_index: u64,
    sol_lamports: u64,
    uav_amount: u64,
) -> Result<()> {
    crate::uav_msg!(
        "uav.fun::claim_stake_rewards tier={} sol={} uav={}",
        ctx.accounts.tier.name,
        sol_lamports,
        uav_amount
    );
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), false, true)?;
    require!(
        sol_lamports > 0 || uav_amount > 0,
        UavError::InvalidStakeAmount
    );
    require!(
        ctx.accounts.mint.key() == ctx.accounts.tier.mint,
        UavError::NftMismatch
    );

    let now = Clock::get()?.unix_timestamp;
    let (max_sol, max_uav) = ctx.accounts.tier.accrued(
        ctx.accounts.position.amount,
        ctx.accounts.position.last_claim_at,
        now,
    );
    // Always enforce accrued caps (zero rate ⇒ max==0 ⇒ only 0 allowed — no vault drain).
    // Client must pass an upper bound >= accrued; program pays the exact accrued amounts.
    require!(sol_lamports >= max_sol, UavError::InvalidStakeAmount);
    require!(uav_amount >= max_uav, UavError::InvalidStakeAmount);
    let pay_sol = max_sol;
    let pay_uav = max_uav;
    require!(pay_sol > 0 || pay_uav > 0, UavError::InvalidStakeAmount);

    let tier_key = ctx.accounts.tier.key();
    let bump = ctx.accounts.tier.reward_vault_bump;
    let seeds: &[&[u8]] = &[b"sreward", tier_key.as_ref(), &[bump]];

    if pay_sol > 0 {
        let rent_min = Rent::get()?.minimum_balance(0);
        require!(
            ctx.accounts
                .reward_vault
                .lamports()
                .saturating_sub(pay_sol)
                >= rent_min,
            UavError::InsufficientVault
        );
        **ctx.accounts.reward_vault.try_borrow_mut_lamports()? = ctx
            .accounts
            .reward_vault
            .lamports()
            .checked_sub(pay_sol)
            .ok_or(UavError::InsufficientVault)?;
        **ctx.accounts.staker.try_borrow_mut_lamports()? = ctx
            .accounts
            .staker
            .lamports()
            .checked_add(pay_sol)
            .ok_or(UavError::MathOverflow)?;
    }

    if pay_uav > 0 {
        require!(
            ctx.accounts.reward_uav_vault.amount >= pay_uav,
            UavError::InsufficientVault
        );
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.reward_uav_vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.staker_ata.to_account_info(),
                    authority: ctx.accounts.reward_vault.to_account_info(),
                },
                &[seeds],
            ),
            pay_uav,
            ctx.accounts.mint.decimals,
        )?;
    }

    let pos = &mut ctx.accounts.position;
    pos.last_claim_at = now;
    pos.claimed_uav = pos
        .claimed_uav
        .checked_add(pay_uav)
        .ok_or(UavError::MathOverflow)?;
    pos.claimed_sol = pos
        .claimed_sol
        .checked_add(pay_sol)
        .ok_or(UavError::MathOverflow)?;
    Ok(())
}

// ── unstake ────────────────────────────────────────────────────────────────

#[derive(Accounts)]
#[instruction(stake_index: u64)]
pub struct Unstake<'info> {
    #[account(mut)]
    pub staker: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        mut,
        seeds = [b"stake_tier", protocol.key().as_ref(), tier.tier_id.as_bytes()],
        bump = tier.bump
    )]
    pub tier: Box<Account<'info, StakeTier>>,

    #[account(
        mut,
        seeds = [
            b"spos",
            tier.key().as_ref(),
            staker.key().as_ref(),
            &stake_index.to_le_bytes()
        ],
        bump = position.bump,
        constraint = position.owner == staker.key() @ UavError::Unauthorized,
        constraint = position.status == StakeStatus::Active @ UavError::StakeNotActive
    )]
    pub position: Box<Account<'info, StakePosition>>,

    /// CHECK: stake vault authority
    #[account(
        seeds = [b"svault", tier.key().as_ref()],
        bump = tier.stake_vault_bump
    )]
    pub stake_vault_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = stake_vault_authority
    )]
    pub stake_vault: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: reward vault (receives early-unstake penalty $UAV)
    #[account(
        mut,
        seeds = [b"sreward", tier.key().as_ref()],
        bump = tier.reward_vault_bump
    )]
    pub reward_vault: UncheckedAccount<'info>,

    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::token_program = token_program,
        associated_token::authority = reward_vault
    )]
    pub reward_uav_vault: InterfaceAccount<'info, TokenAccount>,

    pub mint: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        constraint = staker_ata.mint == tier.mint @ UavError::NftMismatch,
        constraint = staker_ata.owner == staker.key() @ UavError::Unauthorized
    )]
    pub staker_ata: InterfaceAccount<'info, TokenAccount>,

    /// CHECK: optional WalletGate
    #[account(
        seeds = [b"wallet", protocol.key().as_ref(), staker.key().as_ref()],
        bump
    )]
    pub wallet_gate: UncheckedAccount<'info>,

    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn handler_unstake(ctx: Context<Unstake>, _stake_index: u64) -> Result<()> {
    crate::uav_msg!("uav.fun::unstake tier={}", ctx.accounts.tier.name);
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), true, false)?;
    require!(
        ctx.accounts.mint.key() == ctx.accounts.tier.mint,
        UavError::NftMismatch
    );

    let now = Clock::get()?.unix_timestamp;
    let amount = ctx.accounts.position.amount;
    let penalty_bps = ctx
        .accounts
        .tier
        .early_penalty_bps(
            ctx.accounts.position.started_at,
            ctx.accounts.position.unlock_at,
            now,
        )
        .ok_or(UavError::StakeLocked)?;

    // Auto-pay accrued rewards (vault-capped) so unstake never burns pending yield.
    let (max_sol, max_uav) = ctx.accounts.tier.accrued(
        amount,
        ctx.accounts.position.last_claim_at,
        now,
    );
    let tier_key = ctx.accounts.tier.key();
    let rv_bump = ctx.accounts.tier.reward_vault_bump;
    let rv_seeds: &[&[u8]] = &[b"sreward", tier_key.as_ref(), &[rv_bump]];

    let rent_min = Rent::get()?.minimum_balance(0);
    let avail_sol = ctx
        .accounts
        .reward_vault
        .lamports()
        .saturating_sub(rent_min);
    let pay_sol = max_sol.min(avail_sol);
    let pay_uav = max_uav.min(ctx.accounts.reward_uav_vault.amount);

    if pay_sol > 0 {
        **ctx.accounts.reward_vault.try_borrow_mut_lamports()? = ctx
            .accounts
            .reward_vault
            .lamports()
            .checked_sub(pay_sol)
            .ok_or(UavError::InsufficientVault)?;
        **ctx.accounts.staker.try_borrow_mut_lamports()? = ctx
            .accounts
            .staker
            .lamports()
            .checked_add(pay_sol)
            .ok_or(UavError::MathOverflow)?;
    }
    if pay_uav > 0 {
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.reward_uav_vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.staker_ata.to_account_info(),
                    authority: ctx.accounts.reward_vault.to_account_info(),
                },
                &[rv_seeds],
            ),
            pay_uav,
            ctx.accounts.mint.decimals,
        )?;
    }

    let penalty = (amount as u128)
        .saturating_mul(penalty_bps as u128)
        / 10_000u128;
    let penalty = penalty as u64;
    let to_user = amount
        .checked_sub(penalty)
        .ok_or(UavError::MathOverflow)?;

    let sv_bump = ctx.accounts.tier.stake_vault_bump;
    let sv_seeds: &[&[u8]] = &[b"svault", tier_key.as_ref(), &[sv_bump]];

    if to_user > 0 {
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.stake_vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.staker_ata.to_account_info(),
                    authority: ctx.accounts.stake_vault_authority.to_account_info(),
                },
                &[sv_seeds],
            ),
            to_user,
            ctx.accounts.mint.decimals,
        )?;
    }

    if penalty > 0 {
        transfer_checked(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                TransferChecked {
                    from: ctx.accounts.stake_vault.to_account_info(),
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.reward_uav_vault.to_account_info(),
                    authority: ctx.accounts.stake_vault_authority.to_account_info(),
                },
                &[sv_seeds],
            ),
            penalty,
            ctx.accounts.mint.decimals,
        )?;
    }

    ctx.accounts.tier.total_staked = ctx
        .accounts
        .tier
        .total_staked
        .checked_sub(amount)
        .ok_or(UavError::MathOverflow)?;

    let pos = &mut ctx.accounts.position;
    pos.last_claim_at = now;
    pos.claimed_uav = pos
        .claimed_uav
        .checked_add(pay_uav)
        .ok_or(UavError::MathOverflow)?;
    pos.claimed_sol = pos
        .claimed_sol
        .checked_add(pay_sol)
        .ok_or(UavError::MathOverflow)?;
    pos.amount = 0;
    pos.status = StakeStatus::Closed;
    Ok(())
}
