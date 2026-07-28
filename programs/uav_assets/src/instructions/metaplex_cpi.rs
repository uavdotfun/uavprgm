//! Metaplex Token Metadata CPI — pNFT CreateV1 / MintV1 / TransferV1 + legacy helpers.
use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
    sysvar::instructions::ID as SYSVAR_INSTRUCTIONS_ID,
};
use mpl_token_metadata::{
    accounts::{MasterEdition, Metadata, TokenRecord},
    instructions::{
        CreateV1CpiBuilder, LockV1CpiBuilder, MintV1CpiBuilder, SignMetadataCpiBuilder,
        TransferV1CpiBuilder, UnlockV1CpiBuilder, VerifyCollectionV1CpiBuilder,
    },
    types::{Collection, Creator, PrintSupply, TokenStandard},
};

pub use mpl_token_metadata::ID as TOKEN_METADATA_PROGRAM_ID;

/// Metaplex Token Auth Rules program (mainnet/devnet same).
pub const TOKEN_AUTH_RULES_PROGRAM_ID: Pubkey =
    pubkey!("auth9SigNpDKz4sXK1HzxW88VyLn9VwrzDFEumJ9Nup");

pub fn metadata_pda(mint: &Pubkey) -> (Pubkey, u8) {
    Metadata::find_pda(mint)
}

pub fn master_edition_pda(mint: &Pubkey) -> (Pubkey, u8) {
    MasterEdition::find_pda(mint)
}

pub fn token_record_pda(mint: &Pubkey, token: &Pubkey) -> (Pubkey, u8) {
    TokenRecord::find_pda(mint, token)
}

fn push_borsh_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(bytes);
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
    let mut builder = CreateV1CpiBuilder::new(&token_metadata_program);
    builder
        .metadata(&metadata)
        .master_edition(Some(&master_edition))
        .mint(&mint, false)
        .authority(&authority)
        .payer(&payer)
        .update_authority(&update_authority, true)
        .system_program(&system_program)
        .sysvar_instructions(&sysvar_instructions)
        .spl_token_program(Some(&token_program))
        .name(name)
        .symbol(symbol)
        .uri(uri)
        .seller_fee_basis_points(seller_fee_basis_points)
        .creators(vec![Creator {
            address: *update_authority.key,
            verified: true,
            share: 100,
        }])
        .is_mutable(true)
        .token_standard(TokenStandard::ProgrammableNonFungible)
        .collection(Collection {
            verified: false,
            key: collection_mint,
        })
        .print_supply(PrintSupply::Zero)
        .decimals(0);
    if let Some(rs) = rule_set {
        builder.rule_set(rs);
    }
    builder.invoke_signed(&[authority_seeds])?;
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
    MintV1CpiBuilder::new(&token_metadata_program)
        .token(&token)
        .token_owner(Some(&token_owner))
        .metadata(&metadata)
        .master_edition(Some(&master_edition))
        .token_record(Some(&token_record))
        .mint(&mint)
        .authority(&authority)
        .payer(&payer)
        .system_program(&system_program)
        .sysvar_instructions(&sysvar_instructions)
        .spl_token_program(&spl_token_program)
        .spl_ata_program(&spl_ata_program)
        .amount(1)
        .invoke_signed(&[authority_seeds])?;
    Ok(())
}

/// Verify collection on item metadata (works for pNFT + classic).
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
    VerifyCollectionV1CpiBuilder::new(&token_metadata_program)
        .authority(&collection_authority)
        .delegate_record(None)
        .metadata(&metadata)
        .collection_mint(&collection_mint)
        .collection_metadata(Some(&collection_metadata))
        .collection_master_edition(Some(&collection_master_edition))
        .system_program(&system_program)
        .sysvar_instructions(&sysvar_instructions)
        .invoke_signed(&[authority_seeds])?;
    let _ = payer;
    Ok(())
}

/// TransferV1 for pNFT (requires source + destination token records).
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
    let mut builder = TransferV1CpiBuilder::new(&token_metadata_program);
    builder
        .token(&token)
        .token_owner(&token_owner)
        .destination_token(&destination)
        .destination_owner(&destination_owner)
        .mint(&mint)
        .metadata(&metadata)
        .edition(Some(&edition))
        .token_record(Some(&token_record))
        .destination_token_record(Some(&destination_token_record))
        .authority(&authority)
        .payer(&payer)
        .system_program(&system_program)
        .sysvar_instructions(&sysvar_instructions)
        .spl_token_program(&spl_token_program)
        .spl_ata_program(&spl_ata_program)
        .amount(1);
    if let Some(rs) = rule_set {
        if let (Some(prog), Some(rules)) = (auth_rules_program, auth_rules) {
            builder
                .authorization_rules_program(Some(prog))
                .authorization_rules(Some(rules));
        }
        let _ = rs;
    } else {
        builder
            .authorization_rules_program(None)
            .authorization_rules(None);
    }
    if let Some(seeds) = authority_seeds {
        builder.invoke_signed(&[seeds])?;
    } else {
        builder.invoke()?;
    }
    Ok(())
}

/// Lock pNFT TokenRecord — only nft_auth PDA can unlock (blocks external marketplaces).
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
    let mut builder = LockV1CpiBuilder::new(&token_metadata_program);
    builder
        .authority(&nft_authority)
        .token_owner(Some(&token_owner))
        .token(&token)
        .mint(&mint)
        .metadata(&metadata)
        .edition(Some(&edition))
        .token_record(Some(&token_record))
        .payer(&payer)
        .system_program(&system_program)
        .sysvar_instructions(&sysvar_instructions)
        .spl_token_program(Some(&spl_token_program));
    if let Some(rs) = rule_set {
        if let (Some(prog), Some(rules)) = (auth_rules_program, auth_rules) {
            builder
                .authorization_rules_program(Some(prog))
                .authorization_rules(Some(rules));
        }
        let _ = rs;
    }
    builder.invoke_signed(&[authority_seeds])?;
    Ok(())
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
    let mut builder = UnlockV1CpiBuilder::new(&token_metadata_program);
    builder
        .authority(&nft_authority)
        .token_owner(Some(&token_owner))
        .token(&token)
        .mint(&mint)
        .metadata(&metadata)
        .edition(Some(&edition))
        .token_record(Some(&token_record))
        .payer(&payer)
        .system_program(&system_program)
        .sysvar_instructions(&sysvar_instructions)
        .spl_token_program(Some(&spl_token_program));
    if let Some(rs) = rule_set {
        if let (Some(prog), Some(rules)) = (auth_rules_program, auth_rules) {
            builder
                .authorization_rules_program(Some(prog))
                .authorization_rules(Some(rules));
        }
        let _ = rs;
    }
    builder.invoke_signed(&[authority_seeds])?;
    Ok(())
}

pub fn sysvar_instructions_id() -> Pubkey {
    SYSVAR_INSTRUCTIONS_ID
}

/// Legacy SignMetadata (discriminator 7) — keep for collection parent if needed.
pub fn sign_metadata_legacy<'info>(
    metadata: AccountInfo<'info>,
    creator: AccountInfo<'info>,
    token_metadata_program: AccountInfo<'info>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    SignMetadataCpiBuilder::new(&token_metadata_program)
        .metadata(&metadata)
        .creator(&creator)
        .invoke_signed(&[authority_seeds])?;
    Ok(())
}

/// Legacy CreateMetadataAccountV3 used for collection parent NFT (NonFungible).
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
    push_borsh_string(&mut data, name);
    push_borsh_string(&mut data, symbol);
    push_borsh_string(&mut data, uri);
    data.extend_from_slice(&seller_fee_basis_points.to_le_bytes());
    data.push(1u8);
    data.extend_from_slice(&1u32.to_le_bytes());
    data.extend_from_slice(update_authority.key.as_ref());
    data.push(0u8); // verified=false until SignMetadata
    data.push(100u8);
    if let Some(coll) = collection {
        data.push(1u8);
        data.push(0u8);
        data.extend_from_slice(coll.as_ref());
    } else {
        data.push(0u8);
    }
    data.push(0u8); // uses
    data.push(1u8); // is_mutable
    data.push(0u8); // collection_details

    let ix = Instruction {
        program_id: TOKEN_METADATA_PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*metadata.key, false),
            AccountMeta::new_readonly(*mint.key, false),
            AccountMeta::new_readonly(*mint_authority.key, true),
            AccountMeta::new(*payer.key, true),
            AccountMeta::new_readonly(*update_authority.key, false),
            AccountMeta::new_readonly(*system_program.key, false),
            AccountMeta::new_readonly(*rent.key, false),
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
    SignMetadataCpiBuilder::new(&token_metadata_program)
        .metadata(&metadata)
        .creator(&update_authority)
        .invoke_signed(&[authority_seeds])?;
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
    let mut data = vec![17u8];
    data.push(1u8);
    data.extend_from_slice(&0u64.to_le_bytes());
    let ix = Instruction {
        program_id: TOKEN_METADATA_PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*edition.key, false),
            AccountMeta::new(*mint.key, false),
            AccountMeta::new_readonly(*update_authority.key, true),
            AccountMeta::new_readonly(*mint_authority.key, true),
            AccountMeta::new(*payer.key, true),
            AccountMeta::new(*metadata.key, false),
            AccountMeta::new_readonly(*token_program.key, false),
            AccountMeta::new_readonly(*system_program.key, false),
            AccountMeta::new_readonly(*rent.key, false),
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
        program_id: TOKEN_METADATA_PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*metadata.key, false),
            AccountMeta::new_readonly(*update_authority.key, true),
            AccountMeta::new_readonly(*mint.key, false),
            AccountMeta::new_readonly(*edition.key, false),
        ],
        data: vec![35u8],
    };
    invoke_signed(
        &set_ix,
        &[
            metadata,
            update_authority,
            mint,
            edition,
            token_metadata_program,
        ],
        &[authority_seeds],
    )?;
    Ok(())
}

/// Legacy VerifyCollection (unsized) — used by collection verify path.
pub fn verify_collection_item<'info>(
    metadata: AccountInfo<'info>,
    collection_authority: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    collection_mint: AccountInfo<'info>,
    collection_metadata: AccountInfo<'info>,
    collection_master_edition: AccountInfo<'info>,
    token_metadata_program: AccountInfo<'info>,
    authority_seeds: &[&[u8]],
) -> Result<()> {
    let ix = Instruction {
        program_id: TOKEN_METADATA_PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(*metadata.key, false),
            AccountMeta::new_readonly(*collection_authority.key, true),
            AccountMeta::new(*payer.key, true),
            AccountMeta::new_readonly(*collection_mint.key, false),
            AccountMeta::new(*collection_metadata.key, false),
            AccountMeta::new_readonly(*collection_master_edition.key, false),
        ],
        data: vec![18u8],
    };
    invoke_signed(
        &ix,
        &[
            metadata,
            collection_authority,
            payer,
            collection_mint,
            collection_metadata,
            collection_master_edition,
            token_metadata_program,
        ],
        &[authority_seeds],
    )?;
    Ok(())
}
