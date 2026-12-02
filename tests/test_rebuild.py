import os
import tempfile
import unittest

from extpkg import config, rebuild

DISTRO = """Package: libc6
Version: 2.42-1

Package: libplacebo387
Version: 7.387.0-2
Provides: libplacebo-abi

Package: qt6-base
Version: 6.10.1-1
"""

OURS = """Package: moonlight-qt
Version: 6.2.0-0+armbian1~forky
Depends: libc6 (>= 2.38), libplacebo360 (>= 7.360.0), qt6-base | qt5-base
Source: moonlight-qt

Package: moonlight-qt
Version: 6.2.0-0+armbian1.1~forky
Depends: libc6 (>= 2.38), libplacebo360 (>= 7.360.0)

Package: fine
Version: 1.0+armbian1~forky
Depends: libc6, libplacebo-abi, libfoo:any | libc6

Package: other-source
Version: 1.0
Depends: gone-lib
Source: not-ours (1.0)
"""


def fetcher(distro=DISTRO, ours=OURS):
    def fetch(url):
        if "deb.debian.org" in url and "/forky/main/" in url:
            return distro
        if "/forky-utils/binary-amd64/" in url:
            return ours
        return None
    return fetch


def pkg(name, revision=None):
    p = {"name": name, "method": "build", "releases": ["forky"], "architectures": ["amd64"],
         "target": "utils"}
    if revision:
        p["revision"] = revision
    return p


class Parse(unittest.TestCase):
    def test_missing(self):
        names = {"libc6", "qt6-base"}
        f = {"Depends": "libc6 (>= 2.38), libplacebo360 (>= 7.360.0), qt5-base | qt6-base, x:any"}
        self.assertEqual(rebuild.missing(f, names), ["libplacebo360 (>= 7.360.0)", "x:any"])

    def test_pre_depends(self):
        self.assertEqual(rebuild.missing({"Pre-Depends": "gone"}, set()), ["gone"])

    def test_armbian_revision(self):
        self.assertEqual(rebuild.armbian_revision("6.2.0-0+armbian1~forky"), 1)
        self.assertEqual(rebuild.armbian_revision("2.71.0-1+armbian3.2~forky"), 3)
        self.assertIsNone(rebuild.armbian_revision("1:140.17.0+build3-0ubuntu0.24.04.1~mt1"))

    def test_provides(self):
        names = rebuild._names(rebuild.parse_index(DISTRO))
        self.assertIn("libplacebo-abi", names)


class Find(unittest.TestCase):
    def test_finds_removed_library(self):
        found, waiting = rebuild.find("/nonexistent", [pkg("moonlight-qt"), pkg("fine")],
                                      ["forky"], fetch=fetcher())
        self.assertEqual(waiting, [])
        self.assertEqual([r["config"] for r in found], ["moonlight-qt"])
        r = found[0]
        self.assertEqual((r["old"], r["new"]), (1, 2))
        # The newest published version is checked.
        self.assertEqual(r["missing"][0]["version"], "6.2.0-0+armbian1.1~forky")
        self.assertEqual(r["missing"][0]["deps"], ["libplacebo360 (>= 7.360.0)"])

    def test_waits_for_unpublished_revision(self):
        found, waiting = rebuild.find("/nonexistent", [pkg("moonlight-qt", revision=2)],
                                      ["forky"], fetch=fetcher())
        self.assertEqual((found, waiting), ([], ["moonlight-qt"]))

    def test_no_distro_index_checks_nothing(self):
        found, _ = rebuild.find("/nonexistent", [pkg("moonlight-qt")], ["forky"],
                                fetch=lambda url: None)
        self.assertEqual(found, [])

    def test_source_from_control(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "cfg", "debian"))
            with open(os.path.join(d, "cfg", "debian", "control"), "w") as f:
                f.write("Source: not-ours\nMaintainer: x\n")
            found, _ = rebuild.find(d, [pkg("cfg")], ["forky"], fetch=fetcher())
        self.assertEqual(found[0]["missing"][0]["deps"], ["gone-lib"])


class Plan(unittest.TestCase):
    def test_marker_names_dependencies(self):
        found, _ = rebuild.find("/nonexistent", [pkg("moonlight-qt")], ["forky"], fetch=fetcher())
        item = rebuild.plan(found)[0]
        self.assertEqual(item["branch"], "rebuild/moonlight-qt")
        self.assertEqual(item["marker"], "<!-- extpkg-rebuild: moonlight-qt libplacebo360 -->")
        self.assertIn(item["marker"], item["body"])


class Apply(unittest.TestCase):
    def edit(self, text, old, new):
        with tempfile.NamedTemporaryFile("w+", suffix=".yaml", delete=False) as f:
            f.write(text)
        try:
            rebuild.apply(f.name, old, new)
            with open(f.name) as g:
                return g.read()
        finally:
            os.unlink(f.name)

    def test_adds_line_before_releases(self):
        out = self.edit("name: x\n# comment\nreleases:\n- forky\n", 1, 2)
        self.assertEqual(out, "name: x\n# comment\nrevision: 2\nreleases:\n- forky\n")

    def test_raises_existing(self):
        self.assertEqual(self.edit("name: x\nrevision: 3  # why\n", 3, 4), "name: x\nrevision: 4 # why\n")

    def test_appends_without_releases(self):
        self.assertEqual(self.edit("name: x\n", 1, 2), "name: x\nrevision: 2\n")

    def test_refuses_unexpected_revision(self):
        with self.assertRaises(config.ConfigError):
            self.edit("name: x\nrevision: 5\n", 3, 4)


if __name__ == "__main__":
    unittest.main()
