"""Read and repack .deb files with dpkg-deb."""

import os
import re
import shutil
import subprocess
import tempfile

from . import debver, net


class DebError(RuntimeError):
    pass


def control(path):
    """Return Package, Version, Architecture and, when set, Description (first line) and Homepage."""
    r = subprocess.run(["dpkg-deb", "-f", path, "Package", "Version", "Architecture", "Description", "Homepage"],
                       capture_output=True, text=True)
    if r.returncode != 0:
        raise DebError(f"{os.path.basename(path)} is not a valid .deb: {r.stderr.strip()}")
    fields = {}
    for line in r.stdout.splitlines():
        if line[:1] in (" ", "\t"):
            continue      # long description
        k, _, v = line.partition(":")
        fields[k.strip()] = v.strip()
    if not all(fields.get(k) for k in ("Package", "Version", "Architecture")):
        raise DebError(f"{os.path.basename(path)}: control is missing Package, Version or Architecture")
    return fields


def repack_version(version, epoch=None, suffix=""):
    """New version: optional new epoch, upstream version unchanged, suffix appended."""
    base = debver.without_epoch(version) + (suffix or "")
    if epoch is None:
        e, _, _ = debver.split(version)
        epoch = e or None
    return f"{epoch}:{base}" if epoch else base


RELATIONS = ("Depends", "Pre-Depends", "Recommends", "Suggests", "Enhances",
             "Breaks", "Conflicts", "Replaces", "Provides")
# A relation version is the old version, or the old version with one of these
# upper-bound suffixes. Any other version names a different package version.
BOUNDS = ("", ".1~", "+1~")
RELATION = re.compile(r"([a-z0-9][a-z0-9+.-]*)(:[a-z0-9-]+)?(\s*\(\s*(?:<<|<=|=|>=|>>)\s*)([^)\s]+)")


def repack_control(text, old_version, new_version, repacked=None):
    """Control text with the new Version. A relation to a repacked package that names
    the old version gets the new version, so sibling packages stay installable."""
    out, field = [], None
    for line in text.splitlines():
        if line[:1] not in (" ", "\t"):
            field, _, value = line.partition(":")
            if field == "Version":
                line = f"Version: {new_version}"
        if field in RELATIONS and repacked:
            def fix(m):
                ver = m.group(4)
                if (repacked(m.group(1)) and ver.startswith(old_version)
                        and ver[len(old_version):] in BOUNDS):
                    ver = new_version + ver[len(old_version):]
                return m.group(1) + (m.group(2) or "") + m.group(3) + ver
            line = RELATION.sub(fix, line)
        out.append(line)
    return "\n".join(out) + "\n"


def _ar_mtime(path):
    """Timestamp of the first ar member of a .deb."""
    with open(path, "rb") as f:
        head = f.read(8 + 60)
    if head[:8] != b"!<arch>\n":
        raise DebError(f"{os.path.basename(path)} is not an ar archive")
    try:
        return int(head[8 + 16:8 + 28].strip() or 0)
    except ValueError:
        raise DebError(f"{os.path.basename(path)}: bad ar timestamp") from None


def repack(path, new_version, out_dir, repacked=None):
    """Rebuild a .deb with a new Version. Return the new file path.
    repacked(name) tells which relations follow the new version."""
    fields = control(path)
    r = subprocess.run(["dpkg-deb", "-f", path], capture_output=True, text=True)
    if r.returncode != 0:
        raise DebError(f"{os.path.basename(path)}: cannot read control: {r.stderr.strip()}")
    text = repack_control(r.stdout, fields["Version"], new_version, repacked)
    with tempfile.TemporaryDirectory() as tmp:
        root = os.path.join(tmp, "root")
        ctl = os.path.join(tmp, "control")
        with open(ctl, "w") as f:
            f.write(text)
        # fakeroot keeps file ownership through extract and build. Without it,
        # build with root:root ownership, as a normal package build does.
        # Files written now get the input timestamp. dpkg-deb clamps only newer
        # times, so an input dated in the future still gives the same bytes.
        prep = ('dpkg-deb -R "$1" "$2" && cp "$3" "$2/DEBIAN/control" && '
                'find "$2/DEBIAN" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} + && '
                'touch -h -d "@$SOURCE_DATE_EPOCH" "$2" && ')
        if net.have("fakeroot"):
            cmd = ["fakeroot", "sh", "-c", prep + 'dpkg-deb -Zxz -b "$2" "$4"',
                   "sh", path, root, ctl, tmp + "/out.deb"]
        else:
            cmd = ["sh", "-c", prep + 'dpkg-deb --root-owner-group -Zxz -b "$2" "$4"',
                   "sh", path, root, ctl, tmp + "/out.deb"]
        # The same input gives the same bytes: an all-arch package is repacked once
        # per architecture, and the copies must match.
        env = dict(os.environ, SOURCE_DATE_EPOCH=str(_ar_mtime(path)))
        r = subprocess.run(cmd, capture_output=True, text=True, env=env)
        if r.returncode != 0:
            raise DebError(f"repack of {os.path.basename(path)} failed: {r.stderr.strip()[-400:]}")
        dest = os.path.join(out_dir, deb_name(fields["Package"], new_version, fields["Architecture"]))
        shutil.move(tmp + "/out.deb", dest)
    got = control(dest)["Version"]
    if got != new_version:
        raise DebError(f"repack wrote version {got}, expected {new_version}")
    return dest


SAFE_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+~:-]*\.deb$")


def deb_name(package, version, arch):
    """Debian file name: <package>_<version without epoch>_<arch>.deb."""
    name = f"{package}_{debver.without_epoch(version)}_{arch}.deb"
    if not SAFE_NAME.match(name):
        raise DebError(f"unsafe file name from control fields: {name!r}")
    return name
