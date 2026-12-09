# RetroArch: install the libretro cores that Debian packages. Arch has
# about 50, many from git; Debian has 15. retroarch-assets holds all menu
# assets, and retroarch has the joypad profiles. Remove drops the same
# packages. The game launcher offers nestopia for the NES: Debian has no
# mesen.
. "$TRANSFORM_LIB"

python3 - <<'PY'
import re, sys

cores = """retroarch retroarch-assets libretro-core-info
  libretro-beetle-pce-fast libretro-beetle-psx libretro-beetle-vb libretro-beetle-wswan
  libretro-bsnes-mercury-accuracy libretro-bsnes-mercury-balanced libretro-bsnes-mercury-performance
  libretro-desmume libretro-gambatte libretro-genesisplusgx libretro-mgba
  libretro-nestopia libretro-sameboy libretro-snes9x"""

path = "bin/omarchy-install-gaming-retroarch"
text = open(path, encoding="utf-8").read()
found = re.findall(r"^packages=\(\n.*?^\)", text, flags=re.S | re.M)
if len(found) != 1 or "retroarch-joypad-autoconfig-git" not in found[0]:
    sys.exit(f"transform: {path}: expected 1 packages=( ... ) list with the Arch cores, found {len(found)}")
open(path, "w", encoding="utf-8").write(text.replace(found[0], "packages=(\n  " + cores + "\n)"))

path = "bin/omarchy-remove-gaming-retroarch"
text = open(path, encoding="utf-8").read()
found = re.findall(r"^omarchy-pkg-drop \\\n.*?retroarch-joypad-autoconfig-git\n", text, flags=re.S | re.M)
if len(found) != 1:
    sys.exit(f"transform: {path}: expected 1 omarchy-pkg-drop list with the Arch cores, found {len(found)}")
drop = "omarchy-pkg-drop \\\n  " + cores.replace("\n", " \\\n") + "\n"
open(path, "w", encoding="utf-8").write(text.replace(found[0], drop))
PY

replace bin/omarchy-games-retro-cores '  "Nintendo NES / Famicom|mesen"
' '  "Nintendo NES / Famicom|mesen"
  "Nintendo NES / Famicom|nestopia"
' 1
