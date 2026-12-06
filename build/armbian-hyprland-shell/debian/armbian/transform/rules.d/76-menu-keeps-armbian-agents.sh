# Install > AI and Remove > AI list many coding agents and AI apps. Armbian
# ships Claude Code, Codex, OpenCode and the Claude app (desktop full tier),
# and Herdr (every tier). Keep only their entries. adapt.list: done.
. "$TRANSFORM_LIB"

python3 - <<'PY'
import re, sys
path = "default/omarchy/omarchy-menu.jsonc"
keep = {"install": {"cli.claude", "cli.codex", "cli.opencode", "desktop.claude", "desktop.herdr"},
        "remove": {"cli.claude", "cli.codex", "cli.opencode", "desktop.claude"}}
entry = re.compile(r'^\s*"(install|remove)\.ai\.((?:cli|desktop)\.[^"]+)": \{')
out, seen, dropped = [], {"install": set(), "remove": set()}, []
for line in open(path, encoding="utf-8").read().split("\n"):
    m = entry.match(line)
    if m:
        kind, key = m.groups()
        if key not in keep[kind]:
            dropped.append(f"{kind}.{key}")
            continue
        seen[kind].add(key)
    out.append(line)
for kind in keep:
    if seen[kind] != keep[kind]:
        sys.exit(f"transform: {path}: {kind}.ai entries missing: {sorted(keep[kind] - seen[kind])}")
if not dropped:
    sys.exit(f"transform: {path}: no other AI entry to remove")
open(path, "w", encoding="utf-8").write("\n".join(out))
print(f"transform: menu keeps the Armbian agents, removes {len(dropped)} entries")
PY
