# Menu entries without a Debian or Armbian package: hidden until they are
# packaged, as Zen (transform 83). The install fails with "package was not
# found". Maintainer exception to "do not remove a feature" (adapt.list todo).
# Ladybird, Ghostty, WeChat, Epic Games Launcher; the Basecamp, HEY,
# Hunk and Cloudflare command line tools.
. "$TRANSFORM_LIB"

python3 - <<'PY'
import sys
path = "default/omarchy/omarchy-menu.jsonc"
text = open(path, encoding="utf-8").read()
lines = text.split("\n")
keys = (
    '"setup.default.browser.ladybird":', '"install.browser.ladybird":', '"remove.browser.ladybird":',
    '"setup.default.terminal.ghostty":', '"install.terminal.ghostty":',
    '"install.service.wechat":',
    '"install.gaming.epic":', '"remove.gaming.epic":',
    '"install.cli.basecamp":', '"remove.cli.basecamp":',
    '"install.cli.hey":', '"remove.cli.hey":',
    '"install.cli.hunk":', '"remove.cli.hunk":',
    '"install.cli.cloudflare":', '"remove.cli.cloudflare":',
)
for key in keys:
    found = sum(1 for l in lines if l.lstrip().startswith(key))
    if found != 1:
        sys.exit(f"transform: {path}: expected 1 line {key}, found {found}")
lines = [l for l in lines if not l.lstrip().startswith(keys)]
open(path, "w", encoding="utf-8").write("\n".join(lines))
PY
