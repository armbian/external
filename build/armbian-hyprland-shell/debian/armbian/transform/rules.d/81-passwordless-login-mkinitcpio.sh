# Setup > Security > Passwordless Login puts a key file into an mkinitcpio
# initramfs. Debian builds the initramfs with initramfs-tools: show the entry
# only where mkinitcpio is set up. adapt.list: todo.
. "$TRANSFORM_LIB"

python3 - <<'PY'
import sys
path = "default/omarchy/omarchy-menu.jsonc"
key = '"setup.security.passwordless-login": {'
lines = open(path, encoding="utf-8").read().split("\n")
hits = [i for i, l in enumerate(lines) if l.lstrip().startswith(key) and '"when"' not in l]
if len(hits) != 1:
    sys.exit(f"transform: {path}: expected 1 line {key} without when, found {len(hits)}")
i = hits[0]
if '"action":' not in lines[i]:
    sys.exit(f"transform: {path}: no \"action\": on the line {key}")
lines[i] = lines[i].replace('"action":', '"when":"[[ -d /etc/mkinitcpio.conf.d ]]","action":', 1)
open(path, "w", encoding="utf-8").write("\n".join(lines))
PY
