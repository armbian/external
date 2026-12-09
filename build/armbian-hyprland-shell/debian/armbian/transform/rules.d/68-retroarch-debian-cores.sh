# RetroArch: install the libretro cores that Debian packages. Arch has
# about 50, many from git; Debian has 15. retroarch-assets holds all menu
# assets, and retroarch has the joypad profiles.
. "$TRANSFORM_LIB"

python3 - <<'PY'
import re, sys
path = "bin/omarchy-install-gaming-retroarch"
text = open(path, encoding="utf-8").read()
new = """packages=(
  retroarch retroarch-assets libretro-core-info
  libretro-beetle-pce-fast libretro-beetle-psx libretro-beetle-vb libretro-beetle-wswan
  libretro-bsnes-mercury-accuracy libretro-bsnes-mercury-balanced libretro-bsnes-mercury-performance
  libretro-desmume libretro-gambatte libretro-genesisplusgx libretro-mgba
  libretro-nestopia libretro-sameboy libretro-snes9x
)"""
found = re.findall(r"^packages=\(\n.*?^\)", text, flags=re.S | re.M)
if len(found) != 1 or "retroarch-joypad-autoconfig-git" not in found[0]:
    sys.exit(f"transform: {path}: expected 1 packages=( ... ) list with the Arch cores, found {len(found)}")
open(path, "w", encoding="utf-8").write(text.replace(found[0], new))
PY
