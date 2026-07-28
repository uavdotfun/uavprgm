#!/usr/bin/env bash
# One-shot: withdraw hint → close current → redeploy new (calls cycle-redeploy-new-id.sh)
set -euo pipefail
export PATH="$HOME/.local/share/solana/install/active_release/bin:/usr/bin:/bin"
WIN="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp"
DEP="$WIN/programs/target/deploy"
OLD="$(cat "$DEP/CURRENT_PROGRAM_ID.txt" 2>/dev/null | sed 's/NEW_PROGRAM_ID=//' | tr -d '\r\n' || true)"
OLD="${OLD:-9gNtvvukBdVofz1inQRijEyo7JeUALizCqZ7qPVWUAV}"
echo "Closing $OLD"
bash "$WIN/programs/scripts/cycle-close-program.sh" "$OLD"
export OLD_PROGRAM_ID="$OLD"
bash "$WIN/programs/scripts/cycle-redeploy-new-id.sh"
