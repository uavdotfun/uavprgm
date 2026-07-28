use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{self, Token, Transfer};
use crate::state::{
    enforce_wallet_gate, Partnership, PartnershipStatus, Protocol, RewardConfig, UavAccount,
    UavRewardRates,
};
use crate::errors::UavError;

#[derive(Accounts)]
#[instruction(partnership_index: u64)]
pub struct ClaimRewards<'info> {
    #[account(mut)]
    pub partner: Signer<'info>,

    #[account(
        seeds = [b"protocol"],
        bump = protocol.bump,
        constraint = !protocol.paused @ UavError::Paused
    )]
    pub protocol: Box<Account<'info, Protocol>>,

    #[account(
        mut,
        seeds = [b"uav", protocol.key().as_ref(), uav.uav_id.as_bytes()],
        bump = uav.bump,
        constraint = uav.claim_open @ UavError::ClaimClosed
    )]
    pub uav: Box<Account<'info, UavAccount>>,

    /// CHECK: SOL vault PDA
    #[account(
        mut,
        seeds = [b"vault", uav.key().as_ref()],
        bump = uav.vault_bump
    )]
    pub vault: UncheckedAccount<'info>,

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

    /// CHECK: optional UavRewardRates PDA — empty = no on-chain rate cap
    #[account(
        seeds = [b"rates", uav.key().as_ref()],
        bump
    )]
    pub reward_rates: UncheckedAccount<'info>,

    pub system_program: Program<'info, System>,
}

fn read_spl_amount(info: &AccountInfo) -> Result<(Pubkey, Pubkey, u64)> {
    let data = info.try_borrow_data()?;
    require!(data.len() >= 72, UavError::MissingTokenAccounts);
    let mint = Pubkey::new_from_array(data[0..32].try_into().unwrap());
    let owner = Pubkey::new_from_array(data[32..64].try_into().unwrap());
    let amount = u64::from_le_bytes(data[64..72].try_into().unwrap());
    Ok((mint, owner, amount))
}

pub fn handler(
    ctx: Context<ClaimRewards>,
    _partnership_index: u64,
    sol_lamports: u64,
    uav_amount: u64,
    note: String,
) -> Result<()> {
    crate::uav_msg!("uav.fun::claim_rewards sol={} uav_token={}", sol_lamports, uav_amount);
    enforce_wallet_gate(&ctx.accounts.wallet_gate.to_account_info(), false, true)?;
    require!(note.len() <= 128, UavError::StringTooLong);
    require!(sol_lamports > 0 || uav_amount > 0, UavError::InvalidSlots);

    // Cap claim by on-chain daily rates when rates PDA is initialized
    if !ctx.accounts.reward_rates.data_is_empty() {
        let mut data: &[u8] = &ctx.accounts.reward_rates.try_borrow_data()?;
        let rates = UavRewardRates::try_deserialize(&mut data)?;
        if rates.daily_sol_lamports > 0 || rates.daily_uav_raw > 0 {
            let now = Clock::get()?.unix_timestamp;
            let (max_sol, max_uav) = rates.accrued(
                ctx.accounts.partnership.slots,
                ctx.accounts.partnership.last_claim_at,
                now,
            );
            // Allow small slack for clock / rounding (+2%)
            let max_sol_cap = max_sol.saturating_add(max_sol / 50);
            let max_uav_cap = max_uav.saturating_add(max_uav / 50);
            require!(sol_lamports <= max_sol_cap, UavError::ClaimExceedsAccrued);
            require!(uav_amount <= max_uav_cap, UavError::ClaimExceedsAccrued);
            crate::uav_msg!(
                "uav.fun::claim_cap max_sol={} max_uav={}",
                max_sol,
                max_uav
            );
        }
    }

    let uav_key = ctx.accounts.uav.key();
    let protocol_key = ctx.accounts.protocol.key();

    if sol_lamports > 0 {
        require!(
            ctx.accounts.vault.lamports() >= sol_lamports,
            UavError::InsufficientVault
        );
        **ctx.accounts.vault.try_borrow_mut_lamports()? = ctx
            .accounts
            .vault
            .lamports()
            .checked_sub(sol_lamports)
            .ok_or(UavError::InsufficientVault)?;
        **ctx.accounts.partner.try_borrow_mut_lamports()? = ctx
            .accounts
            .partner
            .lamports()
            .checked_add(sol_lamports)
            .ok_or(UavError::MathOverflow)?;

        ctx.accounts.uav.total_sol_out = ctx
            .accounts
            .uav
            .total_sol_out
            .checked_add(sol_lamports)
            .ok_or(UavError::MathOverflow)?;
    }

    if uav_amount > 0 {
        // remaining:
        // reward_config, reward_authority, token_vault, partner_ata, mint, token_program,
        // associated_token_program
        require!(
            ctx.remaining_accounts.len() >= 7,
            UavError::MissingTokenAccounts
        );

        let mut cfg_data: &[u8] = &ctx.remaining_accounts[0].try_borrow_data()?;
        let reward_config = RewardConfig::try_deserialize(&mut cfg_data)?;
        require_keys_eq!(reward_config.protocol, protocol_key);

        let reward_authority_info = ctx.remaining_accounts[1].to_account_info();
        let token_vault_info = ctx.remaining_accounts[2].to_account_info();
        let partner_ata_info = ctx.remaining_accounts[3].to_account_info();
        let mint_info = ctx.remaining_accounts[4].to_account_info();
        let token_program_info = ctx.remaining_accounts[5].to_account_info();
        let associated_token_program_info = ctx.remaining_accounts[6].to_account_info();

        require_keys_eq!(*token_program_info.key, Token::id());
        require_keys_eq!(*associated_token_program_info.key, AssociatedToken::id());
        require_keys_eq!(reward_config.mint, *mint_info.key);

        let (auth_pda, _) = Pubkey::find_program_address(
            &[b"reward_authority", protocol_key.as_ref()],
            ctx.program_id,
        );
        require_keys_eq!(auth_pda, *reward_authority_info.key);

        // Partner ATA must already exist (client creates idempotent ATA before claim).
        // Mixing remaining_accounts with ctx.accounts in one CPI hits Anchor lifetime limits.
        require!(
            !partner_ata_info.data_is_empty(),
            UavError::MissingTokenAccounts
        );

        let (vault_mint, vault_owner, vault_amt) = read_spl_amount(&token_vault_info)?;
        require_keys_eq!(vault_mint, reward_config.mint);
        require_keys_eq!(vault_owner, auth_pda);
        require!(vault_amt >= uav_amount, UavError::InsufficientVault);

        let seeds: &[&[u8]] = &[
            b"reward_authority",
            protocol_key.as_ref(),
            &[reward_config.authority_bump],
        ];

        token::transfer(
            CpiContext::new_with_signer(
                token_program_info,
                Transfer {
                    from: token_vault_info,
                    to: partner_ata_info,
                    authority: reward_authority_info,
                },
                &[seeds],
            ),
            uav_amount,
        )?;
    }

    ctx.accounts.partnership.last_claim_at = Clock::get()?.unix_timestamp;

    emit!(RewardsClaimed {
        uav: uav_key,
        partner: ctx.accounts.partner.key(),
        lamports: sol_lamports,
        uav_amount,
        note,
    });
    Ok(())
}

#[event]
pub struct RewardsClaimed {
    pub uav: Pubkey,
    pub partner: Pubkey,
    pub lamports: u64,
    pub uav_amount: u64,
    pub note: String,
}
