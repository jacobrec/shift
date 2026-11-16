#!/usr/bin/env bash
set -euo pipefail

for script in "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"/assets/gfx/{,*/,*/*/}export_frames.sh; do
    [[ -x "$script" ]] && "$script"
done
