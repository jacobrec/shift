#!/usr/bin/env bash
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

outputs() {
    find "$OUT_DIR" -maxdepth 1 \( -name "$1.png" -o -name "$1_f[0-9]*.png" \) "${@:2}"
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
    [[ $name == bird ]] && name=bird_fly
    if [[ -n "$(outputs "$name")" && -z "$(outputs "$name" ! -newer "$file")" ]]; then
        echo "$name: up to date"
        continue
    fi
    outputs "$name" -delete
    "$ASE" -b "$file" --save-as "$OUT_DIR/${name}_f{frame}.png" >/dev/null
    count=$(outputs "$name" | wc -l | tr -d ' ')
    [[ $count -eq 1 ]] && mv "$OUT_DIR/${name}_f0.png" "$OUT_DIR/$name.png"
    [[ $name == bird_fly ]] && mv "$OUT_DIR/bird_fly_f0.png" "$OUT_DIR/bird_idle.png" && count=$((count - 1))
    echo "$name: exported $count frame(s)"
done
