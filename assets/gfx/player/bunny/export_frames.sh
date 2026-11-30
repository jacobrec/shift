#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE}")" && pwd)"
SOURCE_DIR="$SCRIPT_DIR/aseprite"
OUT_DIR="${1:-$SCRIPT_DIR}"
WINTER_OUT="$OUT_DIR/winter"
SUMMER_OUT="$OUT_DIR/summer"
WINTER_PAL="$SOURCE_DIR/winter.pal"
SUMMER_PAL="$SOURCE_DIR/summer.pal"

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
    find "$WINTER_OUT" "$SUMMER_OUT" -maxdepth 1 \( -name "$1.png" -o -name "$1_f[0-9]*.png" \) "${@:2}"
}

ASE="$(find_aseprite)"
mkdir -p "$WINTER_OUT" "$SUMMER_OUT"

if [[ ! -f "$WINTER_PAL" || ! -f "$SUMMER_PAL" ]]; then
    echo "Missing winter.pal or summer.pal in $SOURCE_DIR" >&2
    exit 1
fi

SWAP_LUA="$(mktemp /tmp/ase_swap.XXXXXX.lua)"
trap 'rm -f "$SWAP_LUA"' EXIT

cat << 'EOF' > "$SWAP_LUA"
local spr = app.activeSprite
if not spr then return end

local winter = Palette{ fromFile = app.params["winter"] }
local summer = Palette{ fromFile = app.params["summer"] }

local colorMap = {}
local count = math.min(#winter, #summer)
for i = 0, count - 1 do
    colorMap[winter:getColor(i).rgbaPixel] = summer:getColor(i)
end

if spr.colorMode == ColorMode.INDEXED then
    local pal = spr.palettes[1]
    for i = 0, #pal - 1 do
        local replacement = colorMap[pal:getColor(i).rgbaPixel]
        if replacement then
            pal:setColor(i, replacement)
        end
    end
else
    for _, cel in ipairs(spr.cels) do
        local img = cel.image
        for it in img:pixels() do
            local replacement = colorMap[it()]
            if replacement then
                it(replacement.rgbaPixel)
            end
        end
    end
end

spr:saveCopyAs(app.params["out"])
EOF

shopt -s nullglob
files=("$SOURCE_DIR"/*.aseprite)
if [[ ${#files[@]} -eq 0 ]]; then
    echo "No .aseprite files in $SOURCE_DIR" >&2
    exit 1
fi

for file in "${files[@]}"; do
    name="$(basename "$file" .aseprite)"

    if [[ -n "$(outputs "$name")" \
       && -z "$(outputs "$name" ! -newer "$file")" \
       && -z "$(outputs "$name" ! -newer "$WINTER_PAL")" \
       && -z "$(outputs "$name" ! -newer "$SUMMER_PAL")" ]]; then
        echo "$name: up to date"
        continue
    fi

    outputs "$name" -delete

    # 1. Export Winter (as-is)
    "$ASE" -b "$file" --save-as "$WINTER_OUT/${name}_f{frame}.png" >/dev/null
    w_count=$(find "$WINTER_OUT" -maxdepth 1 -name "${name}_f[0-9]*.png" | wc -l | tr -d ' ')
    [[ $w_count -eq 1 ]] && mv "$WINTER_OUT/${name}_f0.png" "$WINTER_OUT/$name.png"

    # 2. Export Summer (swapped via Lua)
    "$ASE" -b "$file" \
        --script-param "winter=$WINTER_PAL" \
        --script-param "summer=$SUMMER_PAL" \
        --script-param "out=$SUMMER_OUT/${name}_f{frame}.png" \
        --script "$SWAP_LUA" >/dev/null
    s_count=$(find "$SUMMER_OUT" -maxdepth 1 -name "${name}_f[0-9]*.png" | wc -l | tr -d ' ')
    [[ $s_count -eq 1 ]] && mv "$SUMMER_OUT/${name}_f0.png" "$SUMMER_OUT/$name.png"

    echo "$name: exported winter ($w_count) & summer ($s_count) frame(s)"
done
