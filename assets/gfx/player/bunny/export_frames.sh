#!/usr/bin/env bash
# Exports every frame of every .aseprite file in ./aseprite to ./<name>_f<N>.png
# (N starts at 0), e.g. aseprite/walk.aseprite -> walk_f0.png, walk_f1.png, ...
#
# Usage: ./export_frames.sh [output_dir]
# Set ASEPRITE=/path/to/aseprite if the binary isn't found automatically.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SOURCE_DIR="$SCRIPT_DIR/aseprite"
OUT_DIR="${1:-$SCRIPT_DIR}"

find_aseprite() {
    if [[ -n "${ASEPRITE:-}" ]]; then
        echo "$ASEPRITE"
    elif command -v aseprite >/dev/null 2>&1; then
        command -v aseprite
    elif [[ -x "/Applications/Aseprite.app/Contents/MacOS/aseprite" ]]; then
        echo "/Applications/Aseprite.app/Contents/MacOS/aseprite"
    else
        echo "aseprite not found. Install it or set ASEPRITE=/path/to/aseprite" >&2
        return 1
    fi
}

ASE="$(find_aseprite)"
mkdir -p "$OUT_DIR"

shopt -s nullglob
files=("$SOURCE_DIR"/*.aseprite)
if [[ ${#files[@]} -eq 0 ]]; then
    echo "No .aseprite files in $SOURCE_DIR" >&2
    exit 1
fi

for file in "${files[@]}"; do
    name="$(basename "$file" .aseprite)"
    rm -f "$OUT_DIR/${name}"_f[0-9]*.png
    "$ASE" -b "$file" --save-as "$OUT_DIR/${name}_f{frame}.png" >/dev/null
    count=$(ls "$OUT_DIR/${name}"_f[0-9]*.png 2>/dev/null | wc -l | tr -d ' ')
    echo "$name: exported $count frame(s)"
done
