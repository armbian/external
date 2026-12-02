"""Rebuilds: find published packages of build configs whose dependencies left the release.

A library transition in the distribution (libplacebo360 -> libplacebo387) leaves
our old build with a dependency that apt cannot find. The config does not change,
so no build runs. This check reads the published indexes and finds such packages.

Per release and architecture:
- the names that apt can resolve: packages and Provides of the distribution
  (release, -updates, -security) and of the Armbian repository;
- every dependency name of our newest published binaries.

A dependency with no name in the release is missing. Version ranges are not
checked: a transition removes the package name.

The fix is a new revision of the config: the build runs again against the
current libraries. A config waits while its published revision is older than
its config revision (a rebuild is merged but not published yet).
"""

import gzip
import json
import lzma
import os
import re

from . import config, debver, depcheck, net
from .published import DEFAULT_URL

MARKER = "<!-- extpkg-rebuild: {} -->"
DEBIAN_COMPONENTS = ("main", "contrib", "non-free", "non-free-firmware")
UBUNTU_COMPONENTS = ("main", "restricted", "universe", "multiverse")


def parse_index(text):
    """Stanzas of a Packages file: a list of dicts. Continuation lines are dropped."""
    out = []
    for stanza in text.split("\n\n"):
        f = {}
        for line in stanza.splitlines():
            k, sep, v = line.partition(": ")
            if sep and not line[:1].isspace():
                f[k] = v.strip()
        if "Package" in f:
            out.append(f)
    return out


def _names(stanzas):
    """Package names and the names in Provides."""
    names = set()
    for f in stanzas:
        names.add(f["Package"])
        for p in f.get("Provides", "").split(","):
            p = p.strip().split(" ")[0]
            if p:
                names.add(p)
    return names


def missing(stanza, names):
    """Dependencies of one stanza with no alternative in names, as written in Depends."""
    out = []
    for field in ("Pre-Depends", "Depends"):
        for dep in stanza.get(field, "").split(","):
            dep = dep.strip()
            alts = [re.sub(r"\s*\(.*$", "", a).strip().split(":")[0] for a in dep.split("|")]
            if dep and not any(a in names for a in alts if a):
                out.append(dep)
    return out


def armbian_revision(version):
    """The revision in '...+armbian<rev>[.<n>]~<release>', or None."""
    m = re.search(r"\+armbian(\d+)(?:\.\d+)?~", version)
    return int(m.group(1)) if m else None


def source_names(pkg, directory):
    """Source package names of a config: the config name, the Debian package
    that it packages, and Source: of build/<name>/debian/control."""
    names = {pkg["name"]}
    packaging = pkg.get("packaging") or {}
    if packaging.get("package"):
        names.add(packaging["package"])
    control = os.path.join(directory, pkg["name"], "debian", "control")
    if os.path.exists(control):
        with open(control) as f:
            m = re.search(r"^Source:\s*(\S+)", f.read(), re.M)
        if m:
            names.add(m.group(1))
    return names


def _fetch(url):
    """Text of a Packages index (.xz or .gz), or None when it does not exist."""
    try:
        data = net.get_bytes(url)
    except net.FetchError:
        return None
    if url.endswith(".xz"):
        data = lzma.decompress(data)
    elif url.endswith(".gz"):
        data = gzip.decompress(data)
    return data.decode("utf-8", "replace")


def distro_urls(release, arch, distro):
    """Packages index URLs of the distribution for one release and architecture."""
    if distro == "debian":
        suites = [(depcheck.DEBIAN, release)]
        if release != "sid":
            suites += [(depcheck.DEBIAN, f"{release}-updates"),
                       (depcheck.DEBIAN_SECURITY, f"{release}-security")]
        comps = DEBIAN_COMPONENTS
    else:
        base = depcheck.UBUNTU if arch in ("amd64", "i386") else depcheck.UBUNTU_PORTS
        suites = [(base, release), (base, f"{release}-updates"), (base, f"{release}-security")]
        comps = UBUNTU_COMPONENTS
    return [f"{b}/dists/{s}/{c}/binary-{arch}/Packages.xz" for b, s in suites for c in comps]


def armbian_urls(release, arch, url=DEFAULT_URL):
    url = url.rstrip("/")
    return [f"{url}/dists/{release}/{c}/binary-{a}/Packages.gz"
            for c in ("main", f"{release}-utils", f"{release}-desktop") for a in (arch, "all")]


def load_indexes(release, arch, distro, armbian_url=DEFAULT_URL, fetch=_fetch):
    """(resolvable names, Armbian stanzas) for one release and architecture.
    None when the main distribution index does not load: then nothing is checked."""
    names = set()
    urls = distro_urls(release, arch, distro)
    first = fetch(urls[0])
    if first is None:
        return None
    names |= _names(parse_index(first))
    for u in urls[1:]:
        text = fetch(u)
        if text:
            names |= _names(parse_index(text))
    ours = []
    for u in armbian_urls(release, arch, armbian_url):
        text = fetch(u)
        if text:
            ours += parse_index(text)
    names |= _names(ours)
    return names, ours


def _newest(stanzas):
    """Newest stanza of each package name."""
    best = {}
    for f in stanzas:
        n = f["Package"]
        if n not in best or debver.compare(f.get("Version", "0"), best[n].get("Version", "0")) > 0:
            best[n] = f
    return best


def find(directory, pkgs, releases_all, build_dir=None, armbian_url=DEFAULT_URL, fetch=_fetch):
    """Build configs with a published binary whose dependency left the release.

    Returns (rebuilds, waiting): rebuilds is a list of dicts sorted by config;
    waiting lists configs whose newer revision is not published yet."""
    want = {}
    for pkg in pkgs:
        for rel, arch in config.expand(pkg, releases_all):
            want.setdefault((rel, arch), []).append(pkg)
    by_config, waiting = {}, set()
    for (rel, arch), group in sorted(want.items()):
        loaded = load_indexes(rel, arch, depcheck.distro_of(rel, build_dir), armbian_url, fetch)
        if loaded is None:
            net.warn(f"{rel}/{arch}: no distribution index: not checked")
            continue
        names, ours = loaded
        newest = _newest(ours)
        for pkg in group:
            sources = source_names(pkg, directory)
            rev = pkg.get("revision", 1)
            for name, f in sorted(newest.items()):
                src = f.get("Source", name).split(" ")[0]
                if src not in sources:
                    continue
                gone = missing(f, names)
                if not gone:
                    continue
                published = armbian_revision(f.get("Version", ""))
                if published is not None and published < rev:
                    waiting.add(pkg["name"])
                    continue
                entry = by_config.setdefault(pkg["name"], {
                    "config": pkg["name"], "path": os.path.join(directory, f"{pkg['name']}.yaml"),
                    "old": rev, "new": rev + 1, "missing": []})
                entry["missing"].append({"release": rel, "arch": arch, "package": name,
                                         "version": f.get("Version", ""), "deps": gone})
    rebuilds = [by_config[k] for k in sorted(by_config) if k not in waiting]
    return rebuilds, sorted(waiting)


def plan(rebuilds):
    """One pull request per config: branch, title, body and marker.
    The marker names the missing dependencies: a merged pull request with the
    same marker tried a rebuild already, so the workflow does not open another."""
    out = []
    for r in rebuilds:
        deps = sorted({re.sub(r"\s*\(.*$", "", d) for m in r["missing"] for d in m["deps"]})
        marker = MARKER.format(f"{r['config']} {','.join(deps)}")
        rows = "\n".join(f"| {m['release']} | {m['arch']} | {m['package']} {m['version']} | {', '.join(m['deps'])} |"
                         for m in r["missing"])
        body = (f"Published packages of `{r['config']}` depend on packages that the release no longer has.\n"
                "A library transition in the distribution usually causes this. A new revision builds the\n"
                f"config again against the current libraries: revision {r['old']} -> {r['new']}.\n\n"
                "| Release | Arch | Published package | Missing |\n| --- | --- | --- | --- |\n"
                f"{rows}\n\nFound by the daily rebuild check. The build check of this pull request builds it.\n\n"
                f"{marker}\n")
        out.append({"key": r["config"], "branch": f"rebuild/{r['config']}",
                    "title": f"{r['config']}: rebuild for removed dependencies ({', '.join(deps)})",
                    "body": body, "marker": marker, **r})
    return out


def apply(path, old, new):
    """Set revision from old to new in place. Without a revision line (default 1),
    add one before 'releases:', else at the end. Comments and key order stay."""
    with open(path) as f:
        text = f.read()
    line = re.compile(r"^revision:\s*(\d+)\s*(#.*)?$", re.M)
    m = line.search(text)
    if m:
        if int(m.group(1)) != old:
            raise config.ConfigError(f"{path}: revision is {m.group(1)}, expected {old}")
        text = line.sub(lambda m: f"revision: {new}" + (f" {m.group(2)}" if m.group(2) else ""), text, count=1)
    elif old != 1:
        raise config.ConfigError(f"{path}: no revision line, expected revision {old}")
    elif re.search(r"^releases:", text, re.M):
        text = re.sub(r"^releases:", f"revision: {new}\nreleases:", text, count=1, flags=re.M)
    else:
        text = text.rstrip("\n") + f"\nrevision: {new}\n"
    with open(path, "w") as f:
        f.write(text)


def write_plan(path, items):
    with open(path, "w") as f:
        json.dump(items, f, indent=1)


def apply_item(plan_path, key):
    """Apply the revision of one config of a plan file."""
    with open(plan_path) as f:
        items = json.load(f)
    item = next((i for i in items if i["key"] == key), None)
    if item is None:
        raise config.ConfigError(f"{plan_path}: no config {key!r}")
    apply(item["path"], item["old"], item["new"])
    return item
