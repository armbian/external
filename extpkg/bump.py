"""Upstream bumps: find build configs whose pinned upstream tag has a newer release.

A config with a tag in upstream.ref is a candidate. upstream.bump: off skips it.
upstream.bump_group puts several configs into one pull request.
The tag pattern is upstream.tags, else the prefix of the pinned tag (v1.2.0 gives v*).
A pinned tag that upstream deleted (some projects delete old pre-releases) is
bumped to the newest tag, even when that one is older: the build cannot fetch
the deleted tag.
upstream.bump: releases takes only published GitHub releases, not pre-releases.
It never bumps to an older version: some projects delete their nightly
pre-release tags within a day.
"""

import json
import os
import re

from . import config, debver, github, net, source

MARKER = "<!-- extpkg-bump: {} -->"


def default_pattern(ref):
    """v1.2.0 -> v*, mesa-26.0 -> mesa-*, 251123 -> *."""
    m = re.match(r"^(\D*)", ref)
    return f"{m.group(1)}*"


def _eligible(pkg):
    """A tag in upstream.ref that gives the version. upstream.version or
    version_file set the version themselves: a new tag does not change it."""
    up = pkg.get("upstream") or {}
    ref = str(up.get("ref", "latest"))
    return (pkg["method"] == "build" and up.get("url") and ref != "latest"
            and not up.get("rebase") and not up.get("version") and not up.get("version_file")
            and up.get("bump", "pr") not in ("off", False))


def _ref_line(old):
    """The block-style ref line that apply edits."""
    return re.compile(r"^(\s+ref:\s*)(['\"]?)" + re.escape(old) + r"\2(\s*(?:#.*)?)$", re.M)


def find(directory, names=None, tags_of=source.remote_tags, heads_of=source.remote_heads,
         releases_of=github.stable_tags):
    """Configs with a newer upstream release tag, or with a deleted pinned tag:
    a list of dicts, sorted by config."""
    tags_cache = {}
    found = []
    for pkg in config.load_all(directory, names):
        if not _eligible(pkg):
            continue
        up = pkg["upstream"]
        old = str(up["ref"])
        try:
            if up["url"] not in tags_cache:
                tags_cache[up["url"]] = tags_of(up["url"])
        except net.FetchError as e:
            net.warn(f"{pkg['name']}: {e}")
            continue
        tags = tags_cache[up["url"]]
        try:
            old_ver = source.tag_version(old)
        except ValueError:
            if old in tags:
                net.warn(f"{pkg['name']}: no version in tag {old!r}: skipped")
            continue  # else a branch
        gone = old not in tags
        if gone:
            try:
                if old in heads_of(up["url"]):
                    continue  # a branch with a version in its name
            except net.FetchError as e:
                net.warn(f"{pkg['name']}: {e}")
                continue
        candidates = tags
        if up.get("bump") == "releases":
            try:
                if ("releases", up["url"]) not in tags_cache:
                    tags_cache[("releases", up["url"])] = releases_of(up["url"])
            except net.FetchError as e:
                net.warn(f"{pkg['name']}: {e}")
                continue
            candidates = [t for t in tags_cache[("releases", up["url"])] if t in tags]
        new = source.newest_tag(candidates, up.get("tags") or default_pattern(old))
        if new and gone and up.get("bump") == "releases" \
                and debver.compare(source.tag_version(new), old_ver) <= 0:
            net.warn(f"{pkg['name']}: pinned tag {old!r} is gone upstream and no newer release: skipped")
            continue
        if not new:
            if gone:
                net.warn(f"{pkg['name']}: pinned tag {old!r} is gone upstream and no tag matches")
            continue
        if not gone and debver.compare(source.tag_version(new), old_ver) <= 0:
            continue
        path = os.path.join(directory, f"{pkg['name']}.yaml")
        with open(path) as f:
            if len(_ref_line(old).findall(f.read())) != 1:
                net.warn(f"{pkg['name']}: no single block-style 'ref: {old}' line: skipped")
                continue
        found.append({"config": pkg["name"], "url": up["url"], "old": old, "new": new,
                      "group": up.get("bump_group") or pkg["name"],
                      "gone": gone, "path": path})
    return sorted(found, key=lambda b: b["config"])


def apply(path, old, new):
    """Set upstream.ref from old to new in place. Comments and key order stay.
    A revision above 1 goes back to 1: the new upstream version sorts higher."""
    with open(path) as f:
        text = f.read()
    text, n = _ref_line(old).subn(lambda m: f"{m.group(1)}{m.group(2)}{new}{m.group(2)}{m.group(3)}", text)
    if n != 1:
        raise config.ConfigError(f"{path}: expected one 'ref: {old}' line, found {n}")
    text = re.sub(r"^revision:\s*\d+\s*$", "revision: 1", text, flags=re.M)
    with open(path, "w") as f:
        f.write(text)


def _changes(b):
    url = b["url"].removesuffix(".git")
    if "github.com/" in url and not b.get("gone"):
        return f"[{b['old']}...{b['new']}]({url}/compare/{b['old']}...{b['new']})"
    return ""


def groups(bumps):
    """One pull request per group: branch, title, body, configs and bumps."""
    by = {}
    for b in bumps:
        by.setdefault(b["group"], []).append(b)
    out = []
    for key, items in sorted(by.items()):
        if len(items) == 1 and items[0]["config"] == key:
            title = f"{key}: update upstream to {items[0]['new']}"
        else:
            title = f"{key}: update upstream of {len(items)} packages"
        rows = "\n".join(f"| {b['config']} | {b['old']} | {b['new']} | {_changes(b)} |" for b in items)
        marker = MARKER.format(" ".join(f"{b['config']}={b['new']}" for b in items))
        gone = [b["config"] for b in items if b.get("gone")]
        note = (f"Upstream deleted the pinned tag of: {', '.join(gone)}. The build cannot fetch it.\n\n"
                if gone else "")
        body = ("Newer upstream release tags. The build check of this pull request builds them.\n\n"
                f"{note}| Config | Old | New | Changes |\n| --- | --- | --- | --- |\n"
                f"{rows}\n\n{marker}\n")
        out.append({"key": key, "branch": f"bump/{key}", "title": title, "body": body, "marker": marker,
                    "configs": [b["config"] for b in items], "bumps": items})
    return out


def write_plan(path, plan):
    with open(path, "w") as f:
        json.dump(plan, f, indent=1)


def apply_group(plan_path, key):
    """Apply the bumps of one group of a plan file."""
    with open(plan_path) as f:
        plan = json.load(f)
    group = next((g for g in plan if g["key"] == key), None)
    if group is None:
        raise config.ConfigError(f"{plan_path}: no group {key!r}")
    for b in group["bumps"]:
        apply(b["path"], b["old"], b["new"])
    return group
