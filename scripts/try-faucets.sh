#!/usr/bin/env bash
set -euo pipefail
ADDR=HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
curl -sS -m 25 -X POST 'https://faucet.solana.com/api/request-airdrop' \
  -H 'Content-Type: application/json' \
  -d "{\"pubkey\":\"${ADDR}\",\"amount\":2,\"cluster\":\"devnet\"}" || true
echo
curl -sS -m 25 -X POST 'https://solfaucet.com/api/requestSol' \
  -H 'Content-Type: application/json' \
  -d "{\"address\":\"${ADDR}\",\"network\":\"devnet\"}" || true
echo
export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"
solana balance "$ADDR" -u https://api.devnet.solana.com
