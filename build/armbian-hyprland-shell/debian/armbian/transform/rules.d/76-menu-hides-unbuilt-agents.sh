# Install > AI and Remove > AI list coding agents and apps that Armbian does
# not build (deps.map: source:). Remove their entries. An entry comes back
# when deps.map maps its package. adapt.list: done.
. "$TRANSFORM_LIB"

python3 - "$(dirname "$TRANSFORM_LIB")/../deps.map" <<'PY'
import re, sys
unbuilt = set()
for line in open(sys.argv[1], encoding="utf-8"):
    f = line.split()
    if f and not f[0].startswith("#") and len(f) > 1 and f[1].startswith("source:"):
        unbuilt.add(f[0])
path = "default/omarchy/omarchy-menu.jsonc"
lines = open(path, encoding="utf-8").read().split("\n")
keep, hits = [], {}
entry = re.compile(r'^\s*"(install|remove)\.ai\.[^"]+": \{.*omarchy-(?:pkg|cmd)-present ([a-z0-9+._-]+)"')
for l in lines:
    m = entry.match(l)
    if m and m.group(2) in unbuilt:
        hits.setdefault(m.group(2), []).append(m.group(1))
        continue
    keep.append(l)
if not hits:
    sys.exit(f"transform: {path}: no Install or Remove entry of an unbuilt package")
for name, kinds in sorted(hits.items()):
    if sorted(kinds) != ["install", "remove"]:
        sys.exit(f"transform: {path}: {name}: expected one install and one remove entry, found {kinds}")
open(path, "w", encoding="utf-8").write("\n".join(keep))
print("transform: menu hides " + " ".join(sorted(hits)))
PY
