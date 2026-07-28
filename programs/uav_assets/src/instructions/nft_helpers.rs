//! Shared SPL helpers for partnership NFTs (mint / freeze / thaw / transfer).
use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::invoke_signed;
use anchor_lang::solana_program::program_pack::Pack;
use anchor_spl::token::{self, FreezeAccount, MintTo, ThawAccount, Token, Transfer};
use anchor_spl::token::spl_token;
use crate::instructions::metaplex_cpi::{
    lock_v1_pnft, transfer_v1_pnft, unlock_v1_pnft,
};

pub fn mint_one<'info>(
    token_program: &Program<'info, Token>,
    mint: AccountInfo<'info>,
    to: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    token::mint_to(
        CpiContext::new_with_signer(
            token_program.to_account_info(),
            MintTo {
                mint,
                to,
                authority,
            },
            signer_seeds,
        ),
        1,
    )
}

pub fn freeze_ata<'info>(
    token_program: &Program<'info, Token>,
    account: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    token::freeze_account(CpiContext::new_with_signer(
        token_program.to_account_info(),
        FreezeAccount {
            account,
            mint,
            authority,
        },
        signer_seeds,
    ))
}

pub fn thaw_ata<'info>(
    token_program: &Program<'info, Token>,
    account: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    signer_seeds: &[&[&[u8]]],
) -> Result<()> {
    token::thaw_account(CpiContext::new_with_signer(
        token_program.to_account_info(),
        ThawAccount {
            account,
            mint,
            authority,
        },
        signer_seeds,
    ))
}

pub fn transfer_nft<'info>(
    token_program: &Program<'info, Token>,
    from: AccountInfo<'info>,
    to: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    signer_seeds: Option<&[&[&[u8]]]>,
) -> Result<()> {
    if let Some(seeds) = signer_seeds {
        token::transfer(
            CpiContext::new_with_signer(
                token_program.to_account_info(),
                Transfer {
                    from,
                    to,
                    authority,
                },
                seeds,
            ),
            1,
        )
    } else {
        token::transfer(
            CpiContext::new(
                token_program.to_account_info(),
                Transfer {
                    from,
                    to,
                    authority,
                },
            ),
            1,
        )
    }
}

fn rule_set_opt(pk: Pubkey) -> Option<Pubkey> {
    if pk == Pubkey::default() {
        None
    } else {
        Some(pk)
    }
}

/// pNFT → Unlock + TransferV1 (nft_auth) + optional Lock; classic → SPL path.
#[allow(clippy::too_many_arguments)]
pub fn transfer_partnership_token<'info>(
    token_program: &Program<'info, Token>,
    associated_token_program: AccountInfo<'info>,
    token_metadata_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    from_ata: AccountInfo<'info>,
    to_ata: AccountInfo<'info>,
    from_owner: AccountInfo<'info>,
    to_owner: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    edition: AccountInfo<'info>,
    from_token_record: AccountInfo<'info>,
    to_token_record: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    nft_authority: AccountInfo<'info>,
    auth_rules_program: AccountInfo<'info>,
    auth_rules: AccountInfo<'info>,
    rule_set: Pubkey,
    auth_seeds: &[&[u8]],
    was_frozen: bool,
    relock_after: bool,
) -> Result<()> {
    let is_pnft = !from_token_record.data_is_empty();
    let rs = rule_set_opt(rule_set);
    let auth_prog = rs.map(|_| auth_rules_program.as_ref());
    let auth_acct = rs.map(|_| auth_rules.as_ref());

    if is_pnft {
        let meta_prog_xfer = token_metadata_program.clone();
        let sys_xfer = sysvar_instructions.clone();
        // Metaplex Lock requires TokenOwner — auth rules block external transfers instead.
        if rs.is_none() {
            unlock_v1_pnft(
                token_metadata_program.clone(),
                nft_authority.clone(),
                from_owner.clone(),
                from_ata.clone(),
                mint.clone(),
                metadata.clone(),
                edition.clone(),
                from_token_record.clone(),
                payer.clone(),
                system_program.clone(),
                sysvar_instructions.clone(),
                token_program.to_account_info(),
                rs,
                auth_prog,
                auth_acct,
                auth_seeds,
            )?;
        }
        transfer_v1_pnft(
            meta_prog_xfer,
            from_ata,
            from_owner,
            to_ata.clone(),
            to_owner.clone(),
            mint.clone(),
            metadata.clone(),
            edition.clone(),
            from_token_record,
            to_token_record.clone(),
            nft_authority.clone(),
            payer.clone(),
            system_program.clone(),
            sys_xfer,
            token_program.to_account_info(),
            associated_token_program,
            rs,
            auth_prog,
            auth_acct,
            Some(auth_seeds),
        )?;
        if relock_after && rs.is_none() {
            lock_v1_pnft(
                token_metadata_program,
                nft_authority,
                to_owner,
                to_ata,
                mint,
                metadata,
                edition,
                to_token_record,
                payer,
                system_program,
                sysvar_instructions,
                token_program.to_account_info(),
                rs,
                auth_prog,
                auth_acct,
                auth_seeds,
            )?;
        }
        return Ok(());
    }

    if was_frozen {
        thaw_ata(
            token_program,
            from_ata.clone(),
            mint.clone(),
            nft_authority.clone(),
            &[auth_seeds],
        )?;
    }
    transfer_nft(
        token_program,
        from_ata.clone(),
        to_ata.clone(),
        from_owner,
        None,
    )?;
    if relock_after {
        freeze_ata(
            token_program,
            to_ata,
            mint,
            nft_authority,
            &[auth_seeds],
        )?;
    }
    Ok(())
}

/// Create a 0-decimal NFT mint owned by program PDA (mint + freeze authority = nft_auth).
pub fn create_mint_account<'info>(
    payer: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    rent: &Rent,
    mint_seeds: &[&[u8]],
    authority: &Pubkey,
) -> Result<()> {
    let space = spl_token::state::Mint::LEN;
    let lamports = rent.minimum_balance(space);
    let ix = anchor_lang::solana_program::system_instruction::create_account(
        payer.key,
        mint.key,
        lamports,
        space as u64,
        token_program.key,
    );
    invoke_signed(
        &ix,
        &[payer, mint.clone(), system_program],
        &[mint_seeds],
    )?;

    let ix = spl_token::instruction::initialize_mint2(
        token_program.key,
        mint.key,
        authority,
        Some(authority),
        0,
    )?;
    invoke_signed(&ix, &[mint], &[mint_seeds])?;
    Ok(())
}
