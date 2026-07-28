#!/usr/bin/env bash
# First-time mainnet deploy (or upgrade if already deployed).
# Needs ~4.49 SOL rent-exempt for ~644KB binary (+ buffer for fees).
# Treasury: HeKgJZR7eqW3FoX3AWJ15am7D7cMEDzwav19eNFAS7my
# Program: P1sqG4FwwtR8uJNu2MKGuR6PBxtt8FKrHVhVAJR8UAV
set -euo pipefail
SRC="/mnt/c/Users/alika/OneDrive/Masaüstü/uavdapp/programs"
bash "$SRC/scripts/build-wsl.sh"
bash "$SRC/scripts/deploy.sh" mainnet-beta
echo "==== Post-deploy (optional) ===="
echo "bash $SRC/scripts/mainnet-setup.sh"
