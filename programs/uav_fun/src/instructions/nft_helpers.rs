//! Shared SPL helpers for partnership NFTs (mint / freeze / thaw / transfer).
//!
//! TODO(nft-v2): Metaplex Token Auth Rules + rule_set on transfers — see `metaplex_cpi` lock/unlock auth params.
use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::invoke_signed;
use anchor_lang::solana_program::program_pack::Pack;
use anchor_spl::token::{self, FreezeAccount, MintTo, ThawAccount, Token, Transfer};
use anchor_spl::token::spl_token;
use crate::errors::UavError;
use crate::instructions::metaplex_cpi::{
    master_edition_pda, metadata_pda, token_record_pda, transfer_v1_pnft,
};

/// Validate Metaplex pNFT PDAs for a two-ATA transfer path.
pub fn assert_pnft_accounts(
    mint: &Pubkey,
    from_ata: &Pubkey,
    to_ata: &Pubkey,
    metadata: &Pubkey,
    edition: &Pubkey,
    from_tr: &Pubkey,
    to_tr: &Pubkey,
) -> Result<()> {
    let (em, _) = metadata_pda(mint);
    let (ee, _) = master_edition_pda(mint);
    let (ef, _) = token_record_pda(mint, from_ata);
    let (et, _) = token_record_pda(mint, to_ata);
    require_keys_eq!(em, *metadata, UavError::NftMismatch);
    require_keys_eq!(ee, *edition, UavError::NftMismatch);
    require_keys_eq!(ef, *from_tr, UavError::NftMismatch);
    require_keys_eq!(et, *to_tr, UavError::NftMismatch);
    Ok(())
}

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
    auth_seeds: &[&[u8]],
    was_frozen: bool,
    relock_after: bool,
) -> Result<()> {
    let is_pnft = !from_token_record.data_is_empty();

    if is_pnft {
        let meta_prog_xfer = token_metadata_program.clone();
        let sys_xfer = sysvar_instructions.clone();
        let from_is_auth = from_owner.key() == nft_authority.key();
        // Metaplex Lock/UnlockV1 → InvalidAuthorityType (0x9e). Transfer-only path.
        let _ = (was_frozen, relock_after, token_metadata_program, sysvar_instructions);
        transfer_v1_pnft(
            meta_prog_xfer,
            from_ata,
            from_owner.clone(),
            to_ata.clone(),
            to_owner.clone(),
            mint.clone(),
            metadata.clone(),
            edition.clone(),
            from_token_record,
            to_token_record.clone(),
            from_owner.clone(),
            payer.clone(),
            system_program.clone(),
            sys_xfer,
            token_program.to_account_info(),
            associated_token_program,
            None,
            None,
            None,
            if from_is_auth { Some(auth_seeds) } else { None },
        )?;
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
