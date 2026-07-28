//! Metaplex Token Metadata CPI — hand-encoded instructions (no mpl-token-metadata crate = smaller binary).
use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::{invoke, invoke_signed},
    sysvar::instructions::ID as SYSVAR_INSTRUCTIONS_ID,
};

pub const TOKEN_METADATA_PROGRAM_ID: Pubkey =
    pubkey!("metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s");

/// Metaplex Token Auth Rules program (nft-v2).
pub const TOKEN_AUTH_RULES_PROGRAM_ID: Pubkey =
    pubkey!("auth9SigNpDKz4sXK1HzxW88VyLn9VwrzDFEumJ9Nup");

const MPL: Pubkey = TOKEN_METADATA_PROGRAM_ID;

fn ro(pk: Pubkey, signer: bool) -> AccountMeta {
    AccountMeta::new_readonly(pk, signer)
}

fn mut_acc(pk: Pubkey, signer: bool) -> AccountMeta {
    AccountMeta::new(pk, signer)
}

fn opt_ro(pk: Option<Pubkey>, signer: bool) -> AccountMeta {
    match pk {
        Some(k) => ro(k, signer),
        None => ro(MPL, false),
    }
}

fn push_str(buf: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
    buf.extend_from_slice(b);
}

pub fn metadata_pda(mint: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[b"metadata", MPL.as_ref(), mint.as_ref()],
        &MPL,
    )
}

pub fn master_edition_pda(mint: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[
            b"metadata",
            MPL.as_ref(),
            mint.as_ref(),
            b"edition",
        ],
        &MPL,
    )
}

pub fn token_record_pda(mint: &Pubkey, token: &Pubkey) -> (Pubkey, u8) {
    Pubkey::find_program_address(
        &[
            b"metadata",
            MPL.as_ref(),
            mint.as_ref(),
            b"token_record",
            token.as_ref(),
        ],
        &MPL,
    )
}

/// Truncate UTF-8 safely for Metaplex name (32) / symbol (10).
pub fn truncate_meta(s: &str, max: usize) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if out.len() + ch.len_utf8() > max {
            break;
        }
        out.push(ch);
    }
    out
}

fn append_create_v1_args(
    buf: &mut Vec<u8>,
    name: &str,
    symbol: &str,
    uri: &str,
    seller_fee_basis_points: u16,
    update_authority: &Pubkey,
    collection_mint: Pubkey,
    rule_set: Option<Pubkey>,
) {
    push_str(buf, name);
    push_str(buf, symbol);
    push_str(buf, uri);
    buf.extend_from_slice(&seller_fee_basis_points.to_le_bytes());
    buf.push(1);
    buf.extend_from_slice(&(1u32).to_le_bytes());
    buf.extend_from_slice(update_authority.as_ref());
    buf.push(1);
    buf.push(100);
    buf.push(0);
    buf.push(1);
    buf.push(4); // ProgrammableNonFungible
    buf.push(1);
    buf.push(0);
    buf.extend_from_slice(collection_mint.as_ref());
    buf.push(0);
    buf.push(0);
    match rule_set {
        Some(rs) => {
            buf.push(1);
            buf.extend_from_slice(rs.as_ref());
        }
        None => buf.push(0),
    }
    buf.push(1);
    buf.push(0);
    buf.push(1);
    buf.push(0);
}

/// CreateV1 CPI for ProgrammableNonFungible (mint already exists).
#[allow(clippy::too_many_arguments)]
pub fn create_v1_pnft<'info>(
    token_metadata_program: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    master_edition: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    update_authority: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    name: String,
    symbol: String,
    uri: String,
    seller_fee_basis_points: u16,
    collection_mint: Pubkey,
    rule_set: Option<Pubkey>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let mut data = vec![42u8, 0u8];
    append_create_v1_args(
        &mut data,
        &name,
        &symbol,
        &uri,
        seller_fee_basis_points,
        update_authority.key,
        collection_mint,
        rule_set,
    );
    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*metadata.key, false),
            mut_acc(*master_edition.key, false),
            mut_acc(*mint.key, false),
            ro(*authority.key, true),
            mut_acc(*payer.key, true),
            ro(*update_authority.key, true),
            ro(*system_program.key, false),
            ro(*sysvar_instructions.key, false),
            ro(*token_program.key, false),
        ],
        data,
    };
    invoke_signed(
        &ix,
        &[
            metadata,
            master_edition,
            mint,
            authority,
            payer,
            update_authority,
            system_program,
            sysvar_instructions,
            token_program,
            token_metadata_program,
        ],
        &[authority_seeds],
    )?;
    Ok(())
}

/// MintV1 — mints 1 token into ATA and creates TokenRecord for pNFT.
#[allow(clippy::too_many_arguments)]
pub fn mint_v1_pnft<'info>(
    token_metadata_program: AccountInfo<'info>,
    token: AccountInfo<'info>,
    token_owner: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    master_edition: AccountInfo<'info>,
    token_record: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    spl_token_program: AccountInfo<'info>,
    spl_ata_program: AccountInfo<'info>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let mut data = vec![43u8, 0u8];
    data.extend_from_slice(&1u64.to_le_bytes());
    data.push(0);
    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*token.key, false),
            ro(*token_owner.key, false),
            ro(*metadata.key, false),
            mut_acc(*master_edition.key, false),
            mut_acc(*token_record.key, false),
            mut_acc(*mint.key, false),
            ro(*authority.key, true),
            ro(MPL, false),
            mut_acc(*payer.key, true),
            ro(*system_program.key, false),
            ro(*sysvar_instructions.key, false),
            ro(*spl_token_program.key, false),
            ro(*spl_ata_program.key, false),
            ro(MPL, false),
            ro(MPL, false),
        ],
        data,
    };
    invoke_signed(
        &ix,
        &[
            token,
            token_owner,
            metadata,
            master_edition,
            token_record,
            mint,
            authority,
            payer,
            system_program,
            sysvar_instructions,
            spl_token_program,
            spl_ata_program,
            token_metadata_program,
        ],
        &[authority_seeds],
    )?;
    Ok(())
}

/// Verify collection on item metadata (pNFT + classic).
#[allow(clippy::too_many_arguments)]
pub fn verify_collection_v1<'info>(
    token_metadata_program: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    collection_authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    collection_mint: AccountInfo<'info>,
    collection_metadata: AccountInfo<'info>,
    collection_master_edition: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let _ = payer;
    let data = vec![52u8, 1u8];
    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            ro(*collection_authority.key, true),
            ro(MPL, false),
            mut_acc(*metadata.key, false),
            ro(*collection_mint.key, false),
            mut_acc(*collection_metadata.key, false),
            ro(*collection_master_edition.key, false),
            ro(*system_program.key, false),
            ro(*sysvar_instructions.key, false),
        ],
        data,
    };
    invoke_signed(
        &ix,
        &[
            collection_authority,
            metadata,
            collection_mint,
            collection_metadata,
            collection_master_edition,
            system_program,
            sysvar_instructions,
            token_metadata_program,
        ],
        &[authority_seeds],
    )?;
    Ok(())
}

/// TransferV1 for pNFT.
#[allow(clippy::too_many_arguments)]
pub fn transfer_v1_pnft<'info>(
    token_metadata_program: AccountInfo<'info>,
    token: AccountInfo<'info>,
    token_owner: AccountInfo<'info>,
    destination: AccountInfo<'info>,
    destination_owner: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    edition: AccountInfo<'info>,
    token_record: AccountInfo<'info>,
    destination_token_record: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    spl_token_program: AccountInfo<'info>,
    spl_ata_program: AccountInfo<'info>,
    rule_set: Option<Pubkey>,
    auth_rules_program: Option<&AccountInfo<'info>>,
    auth_rules: Option<&AccountInfo<'info>>,
    authority_seeds: Option<&[&[u8]]>,
) -> Result<()> {
    let mut data = vec![49u8, 0u8];
    data.extend_from_slice(&1u64.to_le_bytes());
    data.push(0);
    let auth_prog = auth_rules_program.map(|a| *a.key);
    let auth_rules_pk = auth_rules.map(|a| *a.key);
    let _ = rule_set;
    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*token.key, false),
            ro(*token_owner.key, false),
            mut_acc(*destination.key, false),
            ro(*destination_owner.key, false),
            ro(*mint.key, false),
            mut_acc(*metadata.key, false),
            ro(*edition.key, false),
            mut_acc(*token_record.key, false),
            mut_acc(*destination_token_record.key, false),
            ro(*authority.key, true),
            mut_acc(*payer.key, true),
            ro(*system_program.key, false),
            ro(*sysvar_instructions.key, false),
            ro(*spl_token_program.key, false),
            ro(*spl_ata_program.key, false),
            opt_ro(auth_prog, false),
            opt_ro(auth_rules_pk, false),
        ],
        data,
    };
    let infos = [
        token,
        token_owner,
        destination,
        destination_owner,
        mint,
        metadata,
        edition,
        token_record,
        destination_token_record,
        authority,
        payer,
        system_program,
        sysvar_instructions,
        spl_token_program,
        spl_ata_program,
        token_metadata_program,
    ];
    if let Some(seeds) = authority_seeds {
        if seeds.is_empty() {
            invoke(&ix, &infos)?;
        } else {
            invoke_signed(&ix, &infos, &[seeds])?;
        }
    } else {
        invoke(&ix, &infos)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn lock_unlock_v1<'info>(
    discriminator: u8,
    token_metadata_program: AccountInfo<'info>,
    nft_authority: AccountInfo<'info>,
    token_owner: AccountInfo<'info>,
    token: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    edition: AccountInfo<'info>,
    token_record: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    spl_token_program: AccountInfo<'info>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let data = vec![discriminator, 0u8, 0];
    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            ro(*nft_authority.key, true),
            ro(*token_owner.key, false),
            mut_acc(*token.key, false),
            ro(*mint.key, false),
            mut_acc(*metadata.key, false),
            ro(*edition.key, false),
            mut_acc(*token_record.key, false),
            mut_acc(*payer.key, true),
            ro(*system_program.key, false),
            ro(*sysvar_instructions.key, false),
            ro(*spl_token_program.key, false),
            ro(MPL, false),
            ro(MPL, false),
        ],
        data,
    };
    let infos = [
        nft_authority,
        token_owner,
        token,
        mint,
        metadata,
        edition,
        token_record,
        payer,
        system_program,
        sysvar_instructions,
        spl_token_program,
        token_metadata_program,
    ];
    if authority_seeds.is_empty() {
        invoke(&ix, &infos)?;
    } else {
        invoke_signed(&ix, &infos, &[authority_seeds])?;
    }
    Ok(())
}

/// Lock pNFT TokenRecord.
#[allow(clippy::too_many_arguments)]
pub fn lock_v1_pnft<'info>(
    token_metadata_program: AccountInfo<'info>,
    nft_authority: AccountInfo<'info>,
    token_owner: AccountInfo<'info>,
    token: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    edition: AccountInfo<'info>,
    token_record: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    spl_token_program: AccountInfo<'info>,
    rule_set: Option<Pubkey>,
    auth_rules_program: Option<&AccountInfo<'info>>,
    auth_rules: Option<&AccountInfo<'info>>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let _ = (rule_set, auth_rules_program, auth_rules);
    lock_unlock_v1(
        46,
        token_metadata_program,
        nft_authority,
        token_owner,
        token,
        mint,
        metadata,
        edition,
        token_record,
        payer,
        system_program,
        sysvar_instructions,
        spl_token_program,
        authority_seeds,
    )
}

/// Unlock pNFT before program-controlled TransferV1.
#[allow(clippy::too_many_arguments)]
pub fn unlock_v1_pnft<'info>(
    token_metadata_program: AccountInfo<'info>,
    nft_authority: AccountInfo<'info>,
    token_owner: AccountInfo<'info>,
    token: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    edition: AccountInfo<'info>,
    token_record: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    sysvar_instructions: AccountInfo<'info>,
    spl_token_program: AccountInfo<'info>,
    rule_set: Option<Pubkey>,
    auth_rules_program: Option<&AccountInfo<'info>>,
    auth_rules: Option<&AccountInfo<'info>>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let _ = (rule_set, auth_rules_program, auth_rules);
    lock_unlock_v1(
        47,
        token_metadata_program,
        nft_authority,
        token_owner,
        token,
        mint,
        metadata,
        edition,
        token_record,
        payer,
        system_program,
        sysvar_instructions,
        spl_token_program,
        authority_seeds,
    )
}

pub fn sysvar_instructions_id() -> Pubkey {
    SYSVAR_INSTRUCTIONS_ID
}

fn sign_metadata_ix<'info>(
    metadata: &AccountInfo<'info>,
    creator: &AccountInfo<'info>,
) -> Instruction {
    Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*metadata.key, false),
            ro(*creator.key, true),
        ],
        data: vec![7u8],
    }
}

/// Legacy CreateMetadataAccountV3 for collection parent (NonFungible).
pub fn create_metadata_account_v3<'info>(
    metadata: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    mint_authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    update_authority: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    rent: AccountInfo<'info>,
    token_metadata_program: AccountInfo<'info>,
    name: &str,
    symbol: &str,
    uri: &str,
    seller_fee_basis_points: u16,
    collection: Option<Pubkey>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let mut data = Vec::with_capacity(128);
    data.push(33u8);
    push_str(&mut data, name);
    push_str(&mut data, symbol);
    push_str(&mut data, uri);
    data.extend_from_slice(&seller_fee_basis_points.to_le_bytes());
    data.push(1u8);
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(update_authority.key.as_ref());
    data.push(0u8);
    data.push(100u8);
    if let Some(coll) = collection {
        data.push(1u8);
        data.push(0u8);
        data.extend_from_slice(coll.as_ref());
    } else {
        data.push(0u8);
    }
    data.push(0u8);
    data.push(1u8);
    data.push(0u8);

    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*metadata.key, false),
            ro(*mint.key, false),
            ro(*mint_authority.key, true),
            mut_acc(*payer.key, true),
            ro(*update_authority.key, false),
            ro(*system_program.key, false),
            ro(*rent.key, false),
        ],
        data,
    };
    invoke_signed(
        &ix,
        &[
            metadata.clone(),
            mint,
            mint_authority.clone(),
            payer,
            update_authority.clone(),
            system_program,
            rent,
            token_metadata_program.clone(),
        ],
        &[authority_seeds],
    )?;
    let sign_ix = sign_metadata_ix(&metadata, &update_authority);
    invoke_signed(
        &sign_ix,
        &[metadata, update_authority, token_metadata_program],
        &[authority_seeds],
    )?;
    Ok(())
}

/// Legacy CreateMasterEditionV3 for collection parent.
pub fn create_master_edition_v3<'info>(
    edition: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    update_authority: AccountInfo<'info>,
    mint_authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    metadata: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    rent: AccountInfo<'info>,
    token_metadata_program: AccountInfo<'info>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let mut data = vec![17u8, 1u8];
    data.extend_from_slice(&0u64.to_le_bytes());
    let ix = Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*edition.key, false),
            mut_acc(*mint.key, false),
            ro(*update_authority.key, true),
            ro(*mint_authority.key, true),
            mut_acc(*payer.key, true),
            mut_acc(*metadata.key, false),
            ro(*token_program.key, false),
            ro(*system_program.key, false),
            ro(*rent.key, false),
        ],
        data,
    };
    invoke_signed(
        &ix,
        &[
            edition.clone(),
            mint.clone(),
            update_authority.clone(),
            mint_authority,
            payer,
            metadata.clone(),
            token_program,
            system_program,
            rent,
            token_metadata_program.clone(),
        ],
        &[authority_seeds],
    )?;
    let set_ix = Instruction {
        program_id: MPL,
        accounts: vec![
            mut_acc(*metadata.key, false),
            ro(*update_authority.key, true),
            ro(*mint.key, false),
            ro(*edition.key, false),
        ],
        data: vec![35u8],
    };
    invoke_signed(
        &set_ix,
        &[metadata, update_authority, mint, edition, token_metadata_program],
        &[authority_seeds],
    )?;
    Ok(())
}
