//! Translations. The gettext files po/<lang>/LC_MESSAGES/armbian-firstrun-gui.po serve
//! both front ends: Slint bundles them for the window (@tr), and this module reads them
//! for the text front end and the messages of the wizard. English needs no file.

use std::collections::HashMap;
use std::sync::RwLock;

// CATALOGS: (language, contents of the .po file). build.rs lists them.
include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

struct Catalog {
    lang: &'static str,
    /// msgid: the translated forms. One form, or one per plural form.
    strings: HashMap<String, Vec<String>>,
    /// Keyboard names (xkeyboard-config).
    keyboards: HashMap<String, Vec<String>>,
}

static CURRENT: RwLock<Option<Catalog>> = RwLock::new(None);

/// The language of a locale that has a translation: "sl_SI.UTF-8" gives "sl",
/// "zh_CN.UTF-8" gives "zh_CN". None: English.
pub fn language_of(locale: &str) -> Option<&'static str> {
    let base = locale.split(['.', '@']).next().unwrap_or("");
    let short = base.split('_').next().unwrap_or("");
    CATALOGS.iter().map(|(l, _)| *l).find(|l| *l == base).or_else(|| CATALOGS.iter().map(|(l, _)| *l).find(|l| *l == short))
}

/// The name of a language in that language, for the switch between it and English.
pub fn native_name(lang: &str) -> &'static str {
    match lang {
        "cs" => "Čeština",
        "de" => "Deutsch",
        "es" => "Español",
        "fr" => "Français",
        "hr" => "Hrvatski",
        "hu" => "Magyar",
        "it" => "Italiano",
        "ja" => "日本語",
        "ko" => "한국어",
        "nl" => "Nederlands",
        "pl" => "Polski",
        "pt" => "Português",
        "ro" => "Română",
        "ru" => "Русский",
        "sk" => "Slovenčina",
        "sl" => "Slovenščina",
        "uk" => "Українська",
        "zh_CN" => "简体中文",
        _ => "English",
    }
}

/// Use the language of `locale`. Returns the language, "" for English.
pub fn set(locale: &str) -> &'static str {
    let lang = language_of(locale);
    let mut cur = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    if cur.as_ref().map(|c| c.lang) == lang {
        return lang.unwrap_or("");
    }
    *cur = lang.and_then(|l| CATALOGS.iter().find(|(c, _)| *c == l)).map(|(l, text)| Catalog {
        lang: l,
        strings: parse(text),
        keyboards: KEYBOARDS.iter().find(|(k, _)| k == l).map(|(_, t)| parse(t)).unwrap_or_default(),
    });
    lang.unwrap_or("")
}

/// The language in use. "" for English.
pub fn current() -> &'static str {
    CURRENT.read().ok().and_then(|c| c.as_ref().map(|c| c.lang)).unwrap_or("")
}

fn lookup(msgid: &str, form: usize) -> Option<String> {
    let cur = CURRENT.read().ok()?;
    let forms = cur.as_ref()?.strings.get(msgid)?;
    forms.get(form).or(forms.first()).filter(|s| !s.is_empty()).cloned()
}

/// Marks a text for translation where it is not translated yet: tr() translates it later.
pub const fn n_(msgid: &'static str) -> &'static str {
    msgid
}

/// The name of a keyboard layout ("Slovenian") in the language in use.
pub fn tr_keyboard(name: &str) -> String {
    let cur = CURRENT.read().ok();
    cur.as_ref()
        .and_then(|c| c.as_ref())
        .and_then(|c| c.keyboards.get(name))
        .and_then(|f| f.first())
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| name.to_string())
}

/// The translation of a text.
pub fn tr(msgid: &str) -> String {
    lookup(msgid, 0).unwrap_or_else(|| msgid.to_string())
}

/// The translation of a text with a number: "{n}" takes the number.
pub fn trn(one: &str, many: &str, n: u64) -> String {
    let form = plural(current(), n);
    let text = lookup(one, form).unwrap_or_else(|| (if n == 1 { one } else { many }).to_string());
    text.replace("{n}", &n.to_string())
}

/// Fill the "{}" places of a text in order, as Slint @tr does. "{0}", "{1}" select an argument.
pub fn fill(text: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut next = 0;
    let mut rest = text;
    while let Some(p) = rest.find('{') {
        out.push_str(&rest[..p].replace("}}", "}"));
        let after = &rest[p + 1..];
        if let Some(stripped) = after.strip_prefix('{') {
            out.push('{');
            rest = stripped;
            continue;
        }
        let Some(end) = after.find('}') else {
            out.push_str(&rest[p..]);
            return out;
        };
        let key = &after[..end];
        let idx = if key.is_empty() {
            next += 1;
            Some(next - 1)
        } else {
            key.parse::<usize>().ok()
        };
        match idx.and_then(|i| args.get(i)) {
            Some(a) => out.push_str(a),
            None => out.push_str(&rest[p..p + end + 2]),
        }
        rest = &after[end + 1..];
    }
    out.push_str(&rest.replace("}}", "}"));
    out
}

/// The plural form of the number for the language, as in the Plural-Forms of its file.
pub fn plural(lang: &str, n: u64) -> usize {
    let (n10, n100) = (n % 10, n % 100);
    let few = (2..=4).contains(&n10) && !(10..20).contains(&n100);
    match lang.split('_').next().unwrap_or("") {
        "zh" | "ja" | "ko" => 0,
        "fr" => usize::from(n > 1),
        "pl" => {
            if n == 1 {
                0
            } else if few {
                1
            } else {
                2
            }
        }
        "cs" | "sk" => {
            if n == 1 {
                0
            } else if (2..=4).contains(&n) {
                1
            } else {
                2
            }
        }
        "ru" | "uk" | "hr" => {
            if n10 == 1 && n100 != 11 {
                0
            } else if few {
                1
            } else {
                2
            }
        }
        "sl" => match n100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        "ro" => {
            if n == 1 {
                0
            } else if n == 0 || (1..20).contains(&n100) {
                1
            } else {
                2
            }
        }
        _ => usize::from(n != 1),
    }
}

/// A string of a .po file: the quoted parts of one or more lines, without escapes.
fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

/// msgid and the translated forms. The context (msgctxt) does not count: the window and
/// the text front end use the same texts.
fn parse(text: &str) -> HashMap<String, Vec<String>> {
    let mut map = HashMap::new();
    let (mut id, mut forms, mut fuzzy) = (None::<String>, Vec::<String>::new(), false);
    // Which string the continuation lines belong to: 0 msgid, 1 msgid_plural or msgctxt, 2 msgstr.
    let mut part = 0;
    let mut flush = |id: &mut Option<String>, forms: &mut Vec<String>, fuzzy: &mut bool| {
        if let Some(i) = id.take() {
            if !i.is_empty() && !*fuzzy && forms.iter().any(|f| !f.is_empty()) {
                map.entry(i).or_insert(std::mem::take(forms));
            }
        }
        forms.clear();
        *fuzzy = false;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            flush(&mut id, &mut forms, &mut fuzzy);
            continue;
        }
        if let Some(flags) = line.strip_prefix("#,") {
            fuzzy = flags.contains("fuzzy");
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("msgctxt ") {
            if id.is_some() {
                flush(&mut id, &mut forms, &mut fuzzy);
            }
            let _ = rest;
            part = 1;
        } else if let Some(rest) = line.strip_prefix("msgid_plural ") {
            let _ = rest;
            part = 1;
        } else if let Some(rest) = line.strip_prefix("msgid ") {
            if id.is_some() {
                flush(&mut id, &mut forms, &mut fuzzy);
            }
            id = Some(unquote(rest));
            part = 0;
        } else if let Some(rest) = line.strip_prefix("msgstr") {
            // msgstr "..." or msgstr[n] "..."
            let rest = rest.trim_start();
            let (idx, value) = match rest.strip_prefix('[') {
                Some(r) => {
                    let (n, v) = r.split_once(']').unwrap_or(("0", r));
                    (n.parse::<usize>().unwrap_or(0), v)
                }
                None => (0, rest),
            };
            if forms.len() <= idx {
                forms.resize(idx + 1, String::new());
            }
            forms[idx] = unquote(value);
            part = 2;
        } else if line.starts_with('"') {
            let more = unquote(line);
            match part {
                0 => {
                    if let Some(i) = id.as_mut() {
                        i.push_str(&more);
                    }
                }
                2 => {
                    if let Some(f) = forms.last_mut() {
                        f.push_str(&more);
                    }
                }
                _ => {}
            }
        }
    }
    flush(&mut id, &mut forms, &mut fuzzy);
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn po_file() {
        let po = "msgid \"\"\nmsgstr \"\"\n\"Language: sl\\n\"\n\n#: ui/app.slint\nmsgctxt \"AppWindow\"\nmsgid \"Password\"\nmsgstr \"Geslo\"\n\nmsgid \"Import {n} SSH key\"\nmsgid_plural \"Import {n} SSH keys\"\nmsgstr[0] \"Uvozi {n} ključ\"\nmsgstr[1] \"Uvozi {n} ključa\"\nmsgstr[2] \"Uvozi {n} ključe\"\nmsgstr[3] \"Uvozi {n} ključev\"\n\n#, fuzzy\nmsgid \"Scan\"\nmsgstr \"Išči\"\n\nmsgid \"Long\"\nmsgstr \"\"\n\"a \\\"b\\\" \"\n\"c\"\n";
        let m = parse(po);
        assert_eq!(m["Password"], ["Geslo"]);
        assert_eq!(m["Import {n} SSH key"].len(), 4);
        assert!(!m.contains_key("Scan"));
        assert!(!m.contains_key(""));
        assert_eq!(m["Long"], ["a \"b\" c"]);
    }

    #[test]
    fn fill_places() {
        assert_eq!(fill("No account {} on {}", &["igor", "GitHub"]), "No account igor on GitHub");
        assert_eq!(fill("{1} / {0}", &["a", "b"]), "b / a");
        assert_eq!(fill("{{x}} {}", &["y"]), "{x} y");
    }

    #[test]
    fn plural_forms() {
        assert_eq!((0..6).map(|n| plural("sl", n)).collect::<Vec<_>>(), [3, 0, 1, 2, 2, 3]);
        assert_eq!([1, 2, 5, 21, 22, 25, 11].map(|n| plural("ru", n)), [0, 1, 2, 0, 1, 2, 2]);
        assert_eq!([0, 1, 2].map(|n| plural("fr", n)), [0, 0, 1]);
        assert_eq!([1, 2, 5].map(|n| plural("de", n)), [0, 1, 1]);
        assert_eq!(plural("ja", 5), 0);
    }

    #[test]
    fn english_without_catalog() {
        assert_eq!(language_of("en_US.UTF-8"), None);
        assert_eq!(tr("Password"), "Password");
        assert_eq!(trn("Import {n} SSH key", "Import {n} SSH keys", 3), "Import 3 SSH keys");
    }
}
