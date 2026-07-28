#!/usr/bin/env bash
set -euo pipefail
curl -fsSL -o /tmp/micromamba.tar.bz2 https://micro.mamba.pm/api/micromamba/linux-64/latest
python3 <<'PY'
import tarfile
from pathlib import Path
Path("/tmp/mm").mkdir(exist_ok=True)
with tarfile.open("/tmp/micromamba.tar.bz2", "r:bz2") as t:
    t.extractall("/tmp/mm")
print("extracted")
PY
ls -la /tmp/mm/bin/micromamba
chmod +x /tmp/mm/bin/micromamba
export MAMBA_ROOT_PREFIX="$HOME/micromamba"
/tmp/mm/bin/micromamba create -y -n uavdev -c conda-forge \
  compilers pkg-config openssl libudev clang cxx-compiler protobuf make cmake
echo MAMBA_ENV_OK
