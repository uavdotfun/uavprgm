#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
TMP="$HOME/.config/solana/airdrop-temp.json"
solana-keygen new --no-bip39-passphrase --force -o "$TMP" >/dev/null
ADDR=$(solana-keygen pubkey "$TMP")
echo "Temp: $ADDR"
solana airdrop 2 -k "$TMP" -u https://api.devnet.solana.com || true
sleep 2
solana airdrop 2 -k "$TMP" -u https://api.devnet.solana.com || true
BAL=$(solana balance -k "$TMP" -u https://api.devnet.solana.com 2>/dev/null | awk '{print $1}')
echo "Temp balance: $BAL"
if [ "${BAL%%.*}" != "0" ] && [ -n "$BAL" ] && [ "$BAL" != "0" ]; then
  TREASURY=HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
  solana transfer "$TREASURY" 1.9 --allow-unfunded-recipient -k "$TMP" -u https://api.devnet.solana.com
  echo "Transferred to treasury"
fi
solana balance "$TREASURY" -u https://api.devnet.solana.com 2>/dev/null || true
