#!/usr/bin/env python3
"""Collect the texts for translation and update the language files.

Run it from the package folder after a change of a text:
    python3 po/update.py

It writes po/armbian-firstrun-gui.pot and adds new texts to po/<lang>/LC_MESSAGES/
armbian-firstrun-gui.po (empty translation), keeps the translations that exist and
removes texts that the code no longer uses.

Texts:
- ui/*.slint: @tr("text"), @tr("one" | "many" % n). The context is the component, as Slint uses it.
- src/*.rs: tr("text"), n_("text"), trn("one", "many", n). No context.
"""
import os
import re
import sys

DOMAIN = "armbian-firstrun-gui"
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)

# Language: Plural-Forms. The order of the plural forms is the one of src/i18n.rs.
LANGUAGES = {
    "cs": "nplurals=3; plural=(n==1) ? 0 : (n>=2 && n<=4) ? 1 : 2;",
    "de": "nplurals=2; plural=(n != 1);",
    "es": "nplurals=2; plural=(n != 1);",
    "fr": "nplurals=2; plural=(n > 1);",
    "hr": "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "hu": "nplurals=2; plural=(n != 1);",
    "it": "nplurals=2; plural=(n != 1);",
    "ja": "nplurals=1; plural=0;",
    "ko": "nplurals=1; plural=0;",
    "nl": "nplurals=2; plural=(n != 1);",
    "pl": "nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "pt": "nplurals=2; plural=(n != 1);",
    "ro": "nplurals=3; plural=(n==1 ? 0 : (n==0 || (n%100 > 0 && n%100 < 20)) ? 1 : 2);",
    "ru": "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "sk": "nplurals=3; plural=(n==1) ? 0 : (n>=2 && n<=4) ? 1 : 2;",
    "sl": "nplurals=4; plural=(n%100==1 ? 0 : n%100==2 ? 1 : n%100==3 || n%100==4 ? 2 : 3);",
    "uk": "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
    "zh_CN": "nplurals=1; plural=0;",
}

STR = r'"((?:[^"\\]|\\.)*)"'


def slint_texts(path):
    """(context, msgid, plural, line) of each @tr in a .slint file."""
    out = []
    component = ""
    for no, line in enumerate(open(path, encoding="utf-8"), 1):
        m = re.match(r"\s*(?:export\s+)?component\s+(\w+)", line)
        if m:
            component = m.group(1)
        if line.lstrip().startswith("//"):
            continue
        for m in re.finditer(r"@tr\(\s*" + STR + r"(?:\s*\|\s*" + STR + r")?", line):
            out.append((component, m.group(1), m.group(2), no))
    return out


def rust_texts(path):
    """("", msgid, plural, line) of each tr, n_ and trn in a .rs file. Tests do not count."""
    out = []
    text = open(path, encoding="utf-8").read()
    text = text.split("#[cfg(test)]")[0]
    for m in re.finditer(r"\btrn\(\s*" + STR + r"\s*,\s*" + STR, text):
        out.append(("", m.group(1), m.group(2), text.count("\n", 0, m.start()) + 1))
    for m in re.finditer(r"\b(?:tr|n_)\(\s*" + STR, text):
        out.append(("", m.group(1), None, text.count("\n", 0, m.start()) + 1))
    return out


def collect():
    """Texts in order of appearance: {(context, msgid): [plural, [places]]}."""
    texts = {}
    files = []
    for folder, ext, fn in (("ui", ".slint", slint_texts), ("src", ".rs", rust_texts)):
        for name in sorted(os.listdir(os.path.join(ROOT, folder))):
            if name.endswith(ext) and name != "i18n.rs":
                files.append((f"{folder}/{name}", fn))
    for rel, fn in files:
        for ctx, msgid, plural, line in fn(os.path.join(ROOT, rel)):
            entry = texts.setdefault((ctx, msgid), [plural, []])
            entry[0] = entry[0] or plural
            entry[1].append(f"{rel}:{line}")
    return texts


def parse_po(path):
    """{(context, msgid): [msgstr forms]} of a .po file."""
    result = {}
    if not os.path.exists(path):
        return result
    ctx, msgid, forms, part = "", None, {}, None

    def flush():
        if msgid:
            result[(ctx, msgid)] = [forms[i] for i in sorted(forms)]

    for raw in open(path, encoding="utf-8"):
        line = raw.strip()
        if not line or line.startswith("#"):
            if not line:
                flush()
                ctx, msgid, forms, part = "", None, {}, None
            continue
        m = re.match(r"(msgctxt|msgid_plural|msgid|msgstr(?:\[(\d+)\])?)\s+" + STR + "$", line)
        if m:
            key, idx, value = m.group(1), m.group(2), m.group(3)
            if key == "msgctxt":
                ctx, part = value, "ctx"
            elif key == "msgid":
                msgid, part = value, "id"
            elif key == "msgid_plural":
                part = "plural"
            else:
                part = int(idx or 0)
                forms[part] = value
        elif line.startswith('"'):
            value = line[1:-1]
            if part == "ctx":
                ctx += value
            elif part == "id":
                msgid += value
            elif isinstance(part, int):
                forms[part] += value
    flush()
    return result


def entry(ctx, msgid, plural, places, forms, nplurals):
    lines = [f"#: {' '.join(places)}"]
    if "{}" in msgid or "{n}" in msgid or re.search(r"\{\d\}", msgid):
        lines.insert(0, "#. Keep the {} and {n} places: the program fills them.")
    if ctx:
        lines.append(f'msgctxt "{ctx}"')
    lines.append(f'msgid "{msgid}"')
    if plural:
        lines.append(f'msgid_plural "{plural}"')
        for i in range(nplurals):
            lines.append(f'msgstr[{i}] "{forms[i] if forms and i < len(forms) else ""}"')
    else:
        lines.append(f'msgstr "{forms[0] if forms else ""}"')
    return "\n".join(lines) + "\n"


def header(lang, plural_forms):
    h = 'msgid ""\nmsgstr ""\n'
    # Slint (polib) needs all these fields.
    h += f'"Project-Id-Version: {DOMAIN}\\n"\n'
    h += '"POT-Creation-Date: 2026-11-29 00:00+0000\\n"\n"PO-Revision-Date: 2026-11-29 00:00+0000\\n"\n'
    h += '"Last-Translator: Armbian <info@armbian.com>\\n"\n"Language-Team: Armbian\\n"\n'
    h += f'"Language: {lang}\\n"\n'
    h += '"MIME-Version: 1.0\\n"\n"Content-Type: text/plain; charset=UTF-8\\n"\n"Content-Transfer-Encoding: 8bit\\n"\n'
    h += f'"Plural-Forms: {plural_forms}\\n"\n'
    return h


def main():
    texts = collect()
    pot = [header("", "nplurals=2; plural=(n != 1);")]
    for (ctx, msgid), (plural, places) in texts.items():
        pot.append(entry(ctx, msgid, plural, places, None, 2))
    with open(os.path.join(HERE, f"{DOMAIN}.pot"), "w", encoding="utf-8") as f:
        f.write("\n".join(pot))
    print(f"{len(texts)} texts")
    for lang, plural_forms in LANGUAGES.items():
        nplurals = int(re.search(r"nplurals=(\d+)", plural_forms).group(1))
        path = os.path.join(HERE, lang, "LC_MESSAGES", f"{DOMAIN}.po")
        old = parse_po(path)
        # A text keeps its translation when only its context changed.
        by_id = {msgid: forms for (_, msgid), forms in old.items()}
        out = [header(lang, plural_forms)]
        missing = 0
        for (ctx, msgid), (plural, places) in texts.items():
            forms = old.get((ctx, msgid)) or by_id.get(msgid)
            if not forms or not all(forms):
                missing += 1
            out.append(entry(ctx, msgid, plural, places, forms, nplurals))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write("\n".join(out))
        print(f"{lang}: {missing} without translation")


if __name__ == "__main__":
    sys.exit(main())
