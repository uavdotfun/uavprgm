/**
 * Thin client helpers for the uav.fun Anchor program.
 */

export const UAV_FUN_PROGRAM_ID = '8B1ErpJ5h4PakrQ5N7fb7yJZ3NkmDkaaL7G42cAguAv';

export function protocolPda(programId = UAV_FUN_PROGRAM_ID) {
  const { PublicKey } = require('@solana/web3.js');
  return PublicKey.findProgramAddressSync([Buffer.from('protocol')], new PublicKey(programId));
}

export function uavPda(programId, protocol, uavId) {
  const { PublicKey } = require('@solana/web3.js');
  return PublicKey.findProgramAddressSync(
    [Buffer.from('uav'), new PublicKey(protocol).toBuffer(), Buffer.from(uavId)],
    new PublicKey(programId),
  );
}

export function vaultPda(programId, uav) {
  const { PublicKey } = require('@solana/web3.js');
  return PublicKey.findProgramAddressSync(
    [Buffer.from('vault'), new PublicKey(uav).toBuffer()],
    new PublicKey(programId),
  );
}

export function partnershipPda(programId, uav, owner, index = 0) {
  const { PublicKey } = require('@solana/web3.js');
  const idx = Buffer.alloc(8);
  idx.writeBigUInt64LE(BigInt(index));
  return PublicKey.findProgramAddressSync(
    [
      Buffer.from('partnership'),
      new PublicKey(uav).toBuffer(),
      new PublicKey(owner).toBuffer(),
      idx,
    ],
    new PublicKey(programId),
  );
}

export function partnerIndexPda(programId, uav, owner) {
  const { PublicKey } = require('@solana/web3.js');
  return PublicKey.findProgramAddressSync(
    [Buffer.from('pidx'), new PublicKey(uav).toBuffer(), new PublicKey(owner).toBuffer()],
    new PublicKey(programId),
  );
}
