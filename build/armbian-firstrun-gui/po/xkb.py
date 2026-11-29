#!/usr/bin/env python3
"""Keyboard names in the languages of the wizard, from xkeyboard-config.

The names of the keyboard layouts come from xkb-data (evdev.xml) in English. Debian
ships no translations of them, so the wizard brings its own: the translations of the
xkeyboard-config project (MIT license), only the layout and variant names.

Run it from the package folder to update po/xkeyboard-config/<lang>.po:
    python3 po/xkb.py [/usr/share/X11/xkb/rules/evdev.xml]
"""
import os
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import update  # noqa: E402

URL = "https://gitlab.freedesktop.org/xkeyboard-config/xkeyboard-config/-/raw/master/po/{}.po"


def descriptions(evdev):
    """The descriptions of all layouts and variants."""
    root = ET.parse(evdev).getroot()
    out = set()
    for tag in ("layout", "variant"):
        for node in root.iter(tag):
            d = node.find("configItem/description")
            if d is not None and d.text:
                out.add(d.text.strip())
    return out


def quote(s):
    return s.replace("\\", "\\\\").replace('"', '\\"')


def main():
    evdev = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/X11/xkb/rules/evdev.xml"
    wanted = descriptions(evdev)
    folder = os.path.join(HERE, "xkeyboard-config")
    os.makedirs(folder, exist_ok=True)
    for lang in update.LANGUAGES:
        text = urllib.request.urlopen(URL.format(lang), timeout=30).read().decode("utf-8")
        tmp = os.path.join(folder, f".{lang}.tmp")
        with open(tmp, "w", encoding="utf-8") as f:
            f.write(text)
        entries = update.parse_po(tmp)
        os.remove(tmp)
        # Fuzzy entries are not marked in parse_po: drop them here.
        fuzzy = set(re.findall(r'#, [^\n]*fuzzy[^\n]*\n(?:#[^\n]*\n)*(?:msgctxt [^\n]*\n)?msgid "((?:[^"\\]|\\.)*)"', text))
        keep = {m: f[0] for (_, m), f in entries.items() if m in wanted and f and f[0] and m not in fuzzy}
        with open(os.path.join(folder, f"{lang}.po"), "w", encoding="utf-8") as f:
            f.write(f"# Keyboard names from xkeyboard-config ({URL.format(lang)}), MIT license.\n")
            f.write('msgid ""\nmsgstr "Content-Type: text/plain; charset=UTF-8\\n"\n\n')
            for m in sorted(keep):
                f.write(f'msgid "{quote(m)}"\nmsgstr "{quote(keep[m])}"\n\n')
        print(f"{lang}: {len(keep)} of {len(wanted)}")


if __name__ == "__main__":
    main()
