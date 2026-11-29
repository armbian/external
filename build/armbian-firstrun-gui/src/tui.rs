//! The wizard in a terminal: a text console or a serial line. Same pages and rules as
//! the window (wizard module). Basic colors only, and ASCII on terminals that may not
//! show Unicode.

use crate::git;
use crate::i18n::{fill, n_, tr, trn};
use unicode_width::UnicodeWidthStr;
use crate::wizard::{self, Msg, Wizard, PAGE_ACCOUNT, PAGE_APPLY, PAGE_CHECK, PAGE_REGION, PAGE_WIFI};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::{cursor, execute, terminal};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::border;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;
use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const ACCENT: Color = Color::Yellow;
/// Main text: bright white. Secondary text: white. Placeholders: gray.
const TEXT: Color = Color::White;
const DIM: Color = Color::Gray;
const FAINT: Color = Color::DarkGray;
const OK: Color = Color::Green;
const ERR: Color = Color::Red;
const COL_MAX: u16 = 100;

/// Symbols. Unicode on terminal emulators with a UTF-8 locale, else ASCII: a serial
/// line (vt220) or the Linux console font may not have them.
struct Glyphs {
    check: &'static str,
    dot: &'static str,
    arrow: &'static str,
    more: &'static str,
    closed: &'static str,
    open: &'static str,
    spin: [&'static str; 4],
    /// Progress bar: done and to do.
    bar: (&'static str, &'static str),
    border: border::Set,
}

const UNICODE: Glyphs = Glyphs {
    check: "✓",
    dot: " · ",
    arrow: "→",
    more: "…",
    closed: "▸",
    open: "▾",
    spin: ["◐", "◓", "◑", "◒"],
    bar: ("█", "░"),
    border: border::ROUNDED,
};
/// The Linux console: the Terminus fonts have lines and blocks, few other symbols.
const LINUX: Glyphs = Glyphs {
    check: "+",
    dot: " · ",
    arrow: "->",
    more: "...",
    closed: "[+]",
    open: "[-]",
    spin: ["|", "/", "-", "\\"],
    bar: ("█", "░"),
    border: border::PLAIN,
};
const ASCII: Glyphs = Glyphs {
    check: "+",
    dot: " | ",
    arrow: "->",
    more: "...",
    closed: "[+]",
    open: "[-]",
    spin: ["|", "/", "-", "\\"],
    bar: ("#", "-"),
    border: border::Set {
        top_left: "+",
        top_right: "+",
        bottom_left: "+",
        bottom_right: "+",
        vertical_left: "|",
        vertical_right: "|",
        horizontal_top: "-",
        horizontal_bottom: "-",
    },
};

fn glyphs() -> &'static Glyphs {
    let term = std::env::var("TERM").unwrap_or_default();
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().to_lowercase();
    let utf8 = locale.contains("utf-8") || locale.contains("utf8");
    if term == "linux" {
        &LINUX
    } else if utf8 && !term.starts_with("vt") && term != "dumb" {
        &UNICODE
    } else {
        &ASCII
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Account,
    RealName,
    Username,
    Password,
    Password2,
    WifiPassword,
    Search,
}
const FIELDS: usize = 7;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Field(Field),
    Customize,
    /// A list: 0 time zone, 1 language, 2 keyboard.
    Pick(usize),
    Shell,
    ImportKeys,
    ImportDotfiles,
    SetUp,
    Next,
    Back,
    Nets,
    Connect,
    Scan,
    Keyboard,
    Skip,
}

enum Apply {
    Running,
    Done,
    Failed,
}

enum ApplyMsg {
    Line(f32, String),
    End(Result<bool, String>),
}

struct App {
    w: Wizard,
    page: i32,
    focus: usize,
    customize: bool,
    /// Quick setup in steps: 0 username, 1 password, 2 the password again.
    step: usize,
    cursor: [usize; FIELDS],
    error: String,
    product: String,
    /// The background of the box: a little lighter than the screen.
    box_bg: Color,
    /// VERSION and BOARD_NAME of /etc/armbian-release, for the top line.
    release: (String, String),
    g: &'static Glyphs,
    // Wi-Fi page.
    wifi_sel: usize,
    wifi_password: String,
    wifi_busy: bool,
    wifi_status: String,
    // Picker: the list, and the page to go back to.
    pick: usize,
    pick_back: i32,
    pick_sel: usize,
    search: String,
    // Apply page.
    apply: Apply,
    progress: f32,
    /// The step of the setup that runs (wizard::setup_step), not translated.
    step_text: &'static str,
    log: Vec<String>,
    apply_rx: Option<Receiver<ApplyMsg>>,
    // A "@user" lookup waits for the pause in the typing.
    pending: Option<(Instant, git::Account)>,
    preset_path: String,
    firstlogin: String,
    /// The keyboard of a Linux console follows the choice at once.
    console: bool,
    /// English instead of the language of the locale (F2).
    english: bool,
    /// The console font that the wizard loaded, and the columns it gives.
    font_file: Option<(String, u16)>,
    start: Instant,
    /// The setup is complete: the wizard ends a moment later, without a key.
    done_at: Option<Instant>,
    /// Draw the whole screen again (Ctrl-L).
    redraw: bool,
    /// Choose the language again (F2).
    relanguage: bool,
    exit: Option<i32>,
}

/// Run the wizard in the terminal. Returns the exit code: 0 the setup is complete,
/// 1 the text prompts of armbian-firstlogin ask instead.
pub fn run(preset: &BTreeMap<String, String>, preset_path: &str, firstlogin: &str, title: Option<String>, dry_run: bool) -> i32 {
    if !std::io::IsTerminal::is_terminal(&std::io::stdin()) || !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
        eprintln!("armbian-firstrun-gui --text needs a terminal");
        return 1;
    }
    let console = std::fs::read_link("/proc/self/fd/0").is_ok_and(|p| {
        p.to_string_lossy().strip_prefix("/dev/tty").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    });
    let font = if console { bigger_font() } else { None };
    size_serial_line();
    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
    let w = Wizard::new(preset, &BTreeMap::new(), tx, dry_run);
    let mut app = App {
        w,
        page: PAGE_CHECK,
        focus: 0,
        customize: false,
        step: 0,
        cursor: [0; FIELDS],
        error: String::new(),
        product: title.unwrap_or_else(|| "Armbian".into()),
        box_bg: box_background(console),
        release: {
            let r = wizard::read_vars("/etc/armbian-release");
            let get = |k: &str| r.get(k).cloned().unwrap_or_default();
            (get("VERSION"), get("BOARD_NAME"))
        },
        g: glyphs(),
        wifi_sel: 0,
        wifi_password: String::new(),
        wifi_busy: false,
        wifi_status: String::new(),
        pick: 0,
        pick_back: PAGE_ACCOUNT,
        pick_sel: 0,
        search: String::new(),
        apply: Apply::Running,
        progress: 0.0,
        step_text: "",
        log: vec![],
        apply_rx: None,
        pending: None,
        preset_path: preset_path.into(),
        firstlogin: firstlogin.into(),
        console,
        english: false,
        font_file: None,
        start: Instant::now(),
        done_at: None,
        redraw: false,
        relanguage: false,
        exit: None,
    };
    app.w.start_check(false);

    // Kernel messages on the console would scroll the screen: only emergencies show.
    let _restore = Restore {
        printk: std::fs::read_to_string("/proc/sys/kernel/printk").ok(),
        palette: box_bg_palette(console),
        font: font.is_some(),
    };
    let _ = std::fs::write("/proc/sys/kernel/printk", "1");
    let Ok(mut term) = ratatui::try_init() else {
        return 1;
    };
    let mut page = app.page;
    let mut locale = String::new();
    let mut last_ip = Instant::now();
    let mut last_check = Instant::now();
    let code = loop {
        // The language follows the locale. On the Linux console, the font follows the language.
        if app.w.locale.value != locale || app.relanguage {
            locale = app.w.locale.value.clone();
            app.relanguage = false;
            app.language(font);
        }
        // A new page draws the whole screen.
        if app.page != page || app.redraw {
            page = app.page;
            app.redraw = false;
            let _ = term.clear();
        }
        if term.draw(|f| app.draw(f)).is_err() {
            break app.wait_for_setup();
        }
        if event::poll(Duration::from_millis(150)).unwrap_or(false) {
            match event::read() {
                Ok(Event::Key(k)) if k.kind != KeyEventKind::Release => app.key(k),
                Ok(_) => {}
                Err(_) => break app.wait_for_setup(),
            }
        }
        while let Ok(msg) = rx.try_recv() {
            app.handle(msg);
        }
        app.apply_messages();
        if let Some((at, acc)) = app.pending.clone() {
            if at.elapsed() >= wizard::GIT_DEBOUNCE {
                app.pending = None;
                wizard::spawn_lookup(&app.w.tx, acc);
            }
        }
        if last_ip.elapsed() >= Duration::from_secs(3) {
            last_ip = Instant::now();
            // A "@user" lookup needs the network.
            if app.w.set_ip(wizard::ip_addresses()) {
                let acc = app.w.git_changed();
                app.lookup_later(acc);
            }
        }
        // fbcon loads its default font again when it takes the screen back from Plymouth,
        // also after the wizard set its font: the console then has more columns. Set it again.
        if let Some((file, cols)) = app.font_file.clone() {
            if terminal::size().is_ok_and(|(c, _)| c > cols + 2) && setfont(&[&file]) {
                app.redraw = true;
            }
        }
        if last_check.elapsed() >= Duration::from_secs(5) {
            last_check = Instant::now();
            if app.page == PAGE_WIFI && !app.wifi_busy {
                app.w.start_check(true);
            }
        }
        if app.done_at.is_some_and(|t| t.elapsed() >= Duration::from_millis(2500)) {
            app.exit = Some(0);
        }
        if let Some(code) = app.exit {
            break code;
        }
    };
    ratatui::restore();
    code
}

/// The console settings that the wizard changes, put back at its end: also after an
/// error or a panic.
struct Restore {
    printk: Option<String>,
    palette: bool,
    font: bool,
}

impl Drop for Restore {
    fn drop(&mut self) {
        if self.palette {
            // The palette of the Linux console as before.
            print!("\x1b]R");
            let _ = std::io::Write::flush(&mut std::io::stdout());
        }
        if self.font {
            restore_font();
        }
        if let Some(level) = self.printk.as_deref().and_then(|p| p.split_whitespace().next()) {
            let _ = std::fs::write("/proc/sys/kernel/printk", level);
        }
    }
}

/// The console font before the wizard. The wizard puts it back at the end.
const SAVED_FONT: &str = "/run/armbian-firstrun-gui.font";

fn setfont(args: &[&str]) -> bool {
    Command::new("setfont").args(args).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// A Linux console on a large screen: a larger font, for about 100 to 120 columns.
/// Fonts of console-setup (Terminus). Returns the font without its character set, for
/// example "TerminusBold28x14". None: the font did not change.
fn bigger_font() -> Option<&'static str> {
    let size = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size").unwrap_or_default();
    let Some((w, h)) = size.trim().split_once(',').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))) else { return None };
    const FONTS: [(u32, u32, &str); 5] =
        [(16, 32, "TerminusBold32x16"), (14, 28, "TerminusBold28x14"), (12, 24, "TerminusBold24x12"), (11, 22, "TerminusBold22x11"), (10, 20, "TerminusBold20x10")];
    let Some(&(_, _, name)) = FONTS.iter().find(|(fw, fh, _)| w / fw >= 100 && h / fh >= 30) else { return None };
    // Lat15 has 256 characters: the console keeps its 16 colors. Uni2 has 512: 8 colors.
    let file = ["Lat15", "Uni2"].iter().map(|set| format!("/usr/share/consolefonts/{set}-{name}.psf.gz")).find(|f| std::path::Path::new(f).exists());
    // Only a font that can be put back changes.
    match file {
        Some(file) if setfont(&["-O", SAVED_FONT]) && setfont(&[&file]) => Some(name),
        _ => None,
    }
}

/// The console character set for a language. Lat15 keeps 16 colors (256 characters).
/// None: the console has no font for the language (Chinese, Japanese, Korean).
fn charset(lang: &str) -> Option<&'static str> {
    match lang.split('_').next().unwrap_or("") {
        "pl" | "cs" | "sk" | "sl" | "hr" | "hu" | "ro" => Some("Lat2"),
        "ru" | "uk" => Some("CyrSlav"),
        "zh" | "ja" | "ko" => None,
        _ => Some("Lat15"),
    }
}

/// The console font from before the wizard.
fn restore_font() {
    setfont(&[SAVED_FONT]);
    let _ = std::fs::remove_file(SAVED_FONT);
}

/// The Linux console has 8 background colors, no gray: the wizard sets its blue (unused)
/// to a dark gray while it runs.
fn box_bg_palette(console: bool) -> bool {
    console && std::env::var("TERM").is_ok_and(|t| t == "linux")
}

fn box_background(console: bool) -> Color {
    if box_bg_palette(console) {
        print!("\x1b]P41c1c1c");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        Color::Blue
    } else if std::ptr::eq(glyphs(), &UNICODE) {
        // Terminal emulators: the 256-color gray.
        Color::Indexed(234)
    } else {
        Color::Reset
    }
}

/// A serial line has no size: ask the terminal, else use 80x24.
fn size_serial_line() {
    if terminal::size().is_ok_and(|(c, r)| c > 0 && r > 0) {
        return;
    }
    let _ = terminal::enable_raw_mode();
    let mut out = std::io::stdout();
    let _ = execute!(out, cursor::SavePosition, cursor::MoveTo(998, 998));
    let pos = cursor::position();
    let _ = execute!(out, cursor::RestorePosition);
    let _ = terminal::disable_raw_mode();
    let (cols, rows) = match pos {
        Ok((x, y)) if x >= 39 && y >= 9 => (x + 1, y + 1),
        _ => (80, 24),
    };
    let _ = Command::new("stty").args(["rows", &rows.to_string(), "cols", &cols.to_string()]).stdin(Stdio::inherit()).status();
}

/// One line of the page. `focus`: the line holds the focused item.
struct Row {
    line: Line<'static>,
    focus: bool,
    cursor: Option<u16>,
}

impl Row {
    fn text(line: impl Into<Line<'static>>) -> Row {
        Row { line: line.into(), focus: false, cursor: None }
    }
    fn blank() -> Row {
        Row::text("")
    }
}

fn dim(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(DIM))
}

/// Key hints: the key in the accent color, the action dimmed. The translations keep the
/// key name at the start ("Tab/Down naprej").
fn hints(msgids: &[&str]) -> Vec<Span<'static>> {
    let mut out = vec![];
    for (i, m) in msgids.iter().enumerate() {
        let key = m.split(' ').next().unwrap_or("");
        let text = tr(m);
        if i > 0 {
            out.push(Span::raw("   "));
        }
        match text.strip_prefix(key) {
            Some(action) => {
                out.push(Span::styled(key.to_string(), Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)));
                out.push(dim(action.to_string()));
            }
            None => out.push(dim(text)),
        }
    }
    out
}

/// Lines of at most `w` columns. The text breaks at `sep` first, then at spaces or "/".
fn wrap(text: &str, sep: &str, w: usize) -> Vec<String> {
    let w = w.max(8);
    let mut lines: Vec<String> = vec![];
    let mut cur = String::new();
    for part in text.split(sep) {
        let add = if cur.is_empty() { part.to_string() } else { format!("{cur}{sep}{part}") };
        if add.width() <= w || cur.is_empty() {
            cur = add;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = part.to_string();
        }
    }
    lines.push(cur);
    // A part longer than the line: cut after a space or "/", else at the width.
    let mut out = vec![];
    for l in lines {
        let mut rest = l.as_str();
        while rest.width() > w {
            let (mut used, mut cut, mut hard) = (0, 0, 0);
            for (i, c) in rest.char_indices() {
                used += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                if used > w {
                    break;
                }
                hard = i + c.len_utf8();
                if c == ' ' || c == '/' {
                    cut = hard;
                }
            }
            let cut = if cut == 0 { hard } else { cut };
            out.push(rest[..cut].trim_end().to_string());
            rest = &rest[cut..];
        }
        out.push(rest.to_string());
    }
    out
}

fn faint(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(FAINT))
}

/// The text in `w` columns: cut or filled with spaces. Wide characters count twice.
fn pad(s: &str, w: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used + cw > w {
            break;
        }
        out.push(c);
        used += cw;
    }
    out.push_str(&" ".repeat(w - used));
    out
}

fn center(s: &str, w: usize) -> String {
    let n = s.width().min(w);
    format!("{}{s}", " ".repeat((w - n) / 2))
}

impl App {
    /// Use the language of the locale. The Linux console shows English when it has no
    /// font for the language, and loads the character set of the language else.
    fn language(&mut self, font: Option<&str>) {
        let lang = crate::i18n::language_of(&self.w.locale.value).unwrap_or("");
        let set = charset(lang);
        if self.english || (self.console && set.is_none()) {
            crate::i18n::set("");
        } else {
            crate::i18n::set(&self.w.locale.value);
        }
        self.w.relabel_keyboards();
        if let (true, Some(font), Some(set)) = (self.console, font, set) {
            let file = format!("/usr/share/consolefonts/{set}-{font}.psf.gz");
            if std::path::Path::new(&file).exists() && setfont(&[&file]) {
                // "TerminusBold24x12": 12 pixels wide.
                let fw: u16 = font.rsplit('x').next().and_then(|n| n.parse().ok()).unwrap_or(8);
                let w: u16 = std::fs::read_to_string("/sys/class/graphics/fb0/virtual_size")
                    .ok()
                    .and_then(|s| s.trim().split(',').next().and_then(|w| w.parse().ok()))
                    .unwrap_or(0);
                self.font_file = Some((file, w / fw.max(1)));
            }
        }
        self.redraw = true;
    }

    /// The key hint of the language switch, in the language it selects. Empty: no switch.
    fn switch_label(&self) -> String {
        let detected = crate::i18n::language_of(&self.w.locale.value).unwrap_or("");
        // The console cannot show this language: English only.
        if detected.is_empty() || (self.console && charset(detected).is_none()) {
            return String::new();
        }
        format!("F2: {}", if self.english { crate::i18n::native_name(detected) } else { "English" })
    }

    fn items(&self) -> Vec<Item> {
        match self.page {
            PAGE_WIFI => {
                let mut v = vec![Item::Nets];
                if self.net().is_some_and(|n| n.secure()) {
                    v.push(Item::Field(Field::WifiPassword));
                }
                v.extend([Item::Connect, Item::Scan, Item::Keyboard, Item::Skip]);
                v
            }
            PAGE_ACCOUNT => {
                match self.step {
                    1 => return vec![Item::Field(Field::Password), Item::Next, Item::Back],
                    2 => return vec![Item::Field(Field::Password2), Item::SetUp, Item::Back],
                    _ => {}
                }
                let mut v = vec![Item::Field(Field::Account), Item::Customize];
                if self.customize {
                    v.extend([Item::Field(Field::RealName), Item::Field(Field::Username), Item::Pick(0), Item::Pick(1)]);
                    if self.w.has_zsh {
                        v.push(Item::Shell);
                    }
                    v.push(Item::Pick(2));
                    if self.w.git_result.is_some() && self.w.git.keys > 0 {
                        v.push(Item::ImportKeys);
                    }
                    if self.w.git_result.is_some() && !self.w.git.dotfiles_url.is_empty() {
                        v.push(Item::ImportDotfiles);
                    }
                }
                v.push(Item::Next);
                v
            }
            PAGE_REGION => vec![Item::Field(Field::Search)],
            _ => vec![],
        }
    }

    fn focused(&self) -> Option<Item> {
        let items = self.items();
        items.get(self.focus.min(items.len().saturating_sub(1))).copied()
    }

    fn focus_on(&mut self, item: Item) {
        if let Some(i) = self.items().iter().position(|&x| x == item) {
            self.focus = i;
        }
    }

    fn net(&self) -> Option<&crate::wifi::Net> {
        self.w.wifi_nets.get(self.wifi_sel)
    }

    fn text(&mut self, f: Field) -> &mut String {
        match f {
            Field::Account => &mut self.w.form.account,
            Field::RealName => &mut self.w.form.realname,
            Field::Username => &mut self.w.form.username,
            Field::Password => &mut self.w.form.password,
            Field::Password2 => &mut self.w.form.password2,
            Field::WifiPassword => &mut self.wifi_password,
            Field::Search => &mut self.search,
        }
    }

    fn lookup_later(&mut self, acc: Option<git::Account>) {
        self.pending = acc.map(|a| (Instant::now(), a));
    }

    fn goto(&mut self, page: i32) {
        self.page = page;
        self.focus = 0;
        self.error.clear();
        // The detected keyboard is used at once: the passwords are typed with it.
        self.keyboard_now();
        if page == PAGE_WIFI {
            self.scan();
        }
    }

    fn scan(&mut self) {
        let Some(iface) = self.w.wifi_iface.clone() else { return };
        self.wifi_busy = true;
        self.wifi_status = tr("Searching for networks…").replace('…', self.g.more);
        wizard::spawn_scan(&self.w.tx, iface);
    }

    fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Checked { id, online, loc, quiet } => {
                if let Some(page) = self.w.checked(self.page, id, online, loc, quiet) {
                    // The location came late on the account page: the page stays.
                    if self.page != page {
                        self.goto(page);
                    } else {
                        self.keyboard_now();
                    }
                }
            }
            Msg::Scanned(r) => {
                self.wifi_busy = false;
                match r {
                    Ok(nets) => {
                        self.wifi_status = if nets.is_empty() { tr("No networks found.") } else { String::new() };
                        // The selected network stays, with its password. Another one: no password.
                        let ssid = self.net().map(|n| n.ssid.clone());
                        let same = ssid.and_then(|s| nets.iter().position(|n| n.ssid == s));
                        self.w.wifi_nets = nets;
                        self.wifi_sel = same.unwrap_or(0);
                        if same.is_none() {
                            self.wifi_password.clear();
                            self.cursor[Field::WifiPassword as usize] = 0;
                        }
                    }
                    Err(e) => {
                        self.wifi_status.clear();
                        self.error = e;
                    }
                }
            }
            Msg::Connected(Ok(())) => {
                self.wifi_busy = false;
                self.wifi_status.clear();
                if self.page == PAGE_WIFI {
                    self.goto(PAGE_ACCOUNT);
                }
                if !self.w.dry_run {
                    // The location comes later and fills the values that the user did not change.
                    self.w.set_ip(wizard::ip_addresses());
                    self.w.start_check(false);
                    let acc = self.w.git_changed();
                    self.lookup_later(acc);
                }
            }
            Msg::Connected(Err(e)) => {
                self.wifi_busy = false;
                self.wifi_status.clear();
                self.error = e;
            }
            Msg::Git { acc, result } => {
                let before = self.w.git.filled;
                self.w.git_answer(acc, result);
                // A new account filled the fields: the password is next.
                if self.w.git.filled != before && self.focused() == Some(Item::Field(Field::Account)) {
                    self.focus_on(Item::Next);
                }
            }
        }
    }

    /// The terminal failed. A running setup must end first: its result is the exit code.
    /// Before the setup: 1, the text prompts.
    fn wait_for_setup(&mut self) -> i32 {
        let Some(rx) = self.apply_rx.take() else { return 1 };
        while let Ok(m) = rx.recv() {
            if let ApplyMsg::End(r) = m {
                return if r == Ok(true) { 0 } else { 1 };
            }
        }
        1
    }

    fn apply_messages(&mut self) {
        let Some(rx) = &self.apply_rx else { return };
        let mut end = None;
        while let Ok(m) = rx.try_recv() {
            match m {
                ApplyMsg::Line(p, l) => {
                    self.progress = p;
                    if let Some(step) = wizard::setup_step(&l) {
                        self.step_text = step;
                    }
                    self.log.push(l);
                }
                ApplyMsg::End(r) => end = Some(r),
            }
        }
        match end {
            Some(Ok(true)) => {
                self.progress = 1.0;
                self.done_at = Some(Instant::now());
                self.apply = Apply::Done;
            }
            Some(Ok(false)) => self.apply = Apply::Failed,
            Some(Err(e)) => {
                self.log.push(e);
                self.apply = Apply::Failed;
            }
            None => return,
        }
        self.apply_rx = None;
    }

    // Input.

    fn key(&mut self, k: KeyEvent) {
        if k.code == KeyCode::F(2) && !self.switch_label().is_empty() {
            self.english = !self.english;
            self.relanguage = true;
            return;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('l') {
            self.redraw = true;
            return;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('d')) {
            // The setup runs: it must finish.
            if self.page != PAGE_APPLY || !matches!(self.apply, Apply::Running) {
                self.exit = Some(1);
            }
            return;
        }
        match self.page {
            PAGE_WIFI => self.key_wifi(k),
            PAGE_ACCOUNT => self.key_account(k),
            PAGE_REGION => self.key_pick(k),
            PAGE_APPLY => self.key_apply(k),
            _ => {}
        }
    }

    fn move_focus(&mut self, k: &KeyEvent) -> bool {
        let n = self.items().len();
        match k.code {
            KeyCode::Tab | KeyCode::Down => self.focus = (self.focus + 1).min(n.saturating_sub(1)),
            KeyCode::BackTab | KeyCode::Up => self.focus = self.focus.saturating_sub(1),
            _ => return false,
        }
        true
    }

    /// Edit the focused field. True: the text changed.
    fn edit(&mut self, f: Field, k: &KeyEvent) -> bool {
        let i = f as usize;
        let mut cur = self.cursor[i];
        let t = self.text(f);
        let len = t.chars().count();
        cur = cur.min(len);
        let byte = |t: &str, c: usize| t.char_indices().nth(c).map_or(t.len(), |(b, _)| b);
        let changed = match k.code {
            KeyCode::Char(c) if !k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
                let b = byte(t, cur);
                t.insert(b, c);
                cur += 1;
                true
            }
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                let b = byte(t, cur);
                t.replace_range(..b, "");
                cur = 0;
                true
            }
            KeyCode::Backspace if cur > 0 => {
                let b = byte(t, cur - 1);
                t.remove(b);
                cur -= 1;
                true
            }
            KeyCode::Delete if cur < len => {
                let b = byte(t, cur);
                t.remove(b);
                true
            }
            KeyCode::Left => {
                cur = cur.saturating_sub(1);
                false
            }
            KeyCode::Right => {
                cur = (cur + 1).min(len);
                false
            }
            KeyCode::Home => {
                cur = 0;
                false
            }
            KeyCode::End => {
                cur = len;
                false
            }
            _ => false,
        };
        self.cursor[i] = cur;
        if changed {
            self.error.clear();
            match f {
                Field::Account => {
                    let text = self.w.form.account.clone();
                    let acc = self.w.account_edited(&text);
                    self.lookup_later(acc);
                }
                Field::RealName => {
                    let text = self.w.form.realname.clone();
                    self.w.realname_edited(&text);
                }
                Field::Username => {
                    let text = self.w.form.username.clone();
                    self.w.username_edited(&text);
                }
                Field::Search => {
                    let text = self.search.clone();
                    self.w.list(self.pick).filter(&text);
                    self.pick_sel = usize::try_from(self.w.list(self.pick).current()).unwrap_or(0);
                }
                _ => {}
            }
        }
        changed
    }

    fn key_account(&mut self, k: KeyEvent) {
        let Some(item) = self.focused() else { return };
        let activate = matches!(k.code, KeyCode::Enter) || (k.code == KeyCode::Char(' ') && !matches!(item, Item::Field(_)));
        if k.code == KeyCode::Esc {
            if self.step > 0 {
                self.to_step(self.step - 1);
            } else if self.customize {
                self.customize = false;
                self.focus_on(Item::Customize);
            }
            return;
        }
        // The buttons are in one line.
        if matches!(item, Item::Next | Item::SetUp | Item::Back) && matches!(k.code, KeyCode::Left | KeyCode::Right) && self.step > 0 {
            self.focus_on(if k.code == KeyCode::Left { Item::Back } else if self.step == 1 { Item::Next } else { Item::SetUp });
            return;
        }
        if activate {
            match item {
                Item::Customize => {
                    self.customize = !self.customize;
                    self.focus_on(Item::Customize);
                }
                Item::Pick(n) => self.open_pick(n, false),
                Item::Shell => self.w.form.shell = if self.w.form.shell == "zsh" { "bash".into() } else { "zsh".into() },
                Item::ImportKeys => self.w.form.import_keys = !self.w.form.import_keys,
                Item::ImportDotfiles => self.w.form.import_dotfiles = !self.w.form.import_dotfiles,
                Item::Back => self.to_step(self.step - 1),
                Item::Next | Item::Field(Field::Account) | Item::Field(Field::Password) => self.next_step(),
                Item::SetUp | Item::Field(Field::Password2) => self.set_up(),
                _ => self.focus = (self.focus + 1).min(self.items().len() - 1),
            }
            return;
        }
        if self.move_focus(&k) {
            return;
        }
        if let Item::Field(f) = item {
            self.edit(f, &k);
        } else if item == Item::Shell && matches!(k.code, KeyCode::Left | KeyCode::Right) {
            self.w.form.shell = if k.code == KeyCode::Right { "zsh".into() } else { "bash".into() };
        }
    }

    fn to_step(&mut self, step: usize) {
        self.step = step;
        self.focus = 0;
        self.redraw = true;
        if step == 0 && self.customize {
            // Back from the password: the focus goes to the username.
            self.focus_on(Item::Field(Field::Account));
        }
    }

    /// Next on the username or the password step: only with a valid answer.
    fn next_step(&mut self) {
        self.error.clear();
        if self.step == 0 {
            if let Err(e) = self.w.check_account() {
                self.error = e;
                return;
            }
            self.to_step(1);
        } else if self.w.form.password.is_empty() {
            self.error = tr("Enter a password.");
        } else {
            self.w.form.password2.clear();
            self.cursor[Field::Password2 as usize] = 0;
            self.to_step(2);
        }
    }

    /// The last step. Different passwords: both again, from the password step.
    fn set_up(&mut self) {
        if !self.w.form.password.is_empty() && self.w.form.password != self.w.form.password2 {
            self.w.form.password.clear();
            self.w.form.password2.clear();
            self.cursor[Field::Password as usize] = 0;
            self.to_step(1);
            self.error = tr("The passwords are not the same. Type the password again.");
            return;
        }
        self.apply();
    }

    fn key_wifi(&mut self, k: KeyEvent) {
        let Some(item) = self.focused() else { return };
        if item == Item::Nets && matches!(k.code, KeyCode::Up | KeyCode::Down) {
            let n = self.w.wifi_nets.len();
            if k.code == KeyCode::Up && self.wifi_sel > 0 {
                self.wifi_sel -= 1;
                self.wifi_password.clear();
                return;
            }
            if k.code == KeyCode::Down && self.wifi_sel + 1 < n {
                self.wifi_sel += 1;
                self.wifi_password.clear();
                return;
            }
        }
        // The buttons are in one line.
        let buttons = matches!(item, Item::Connect | Item::Scan | Item::Keyboard | Item::Skip);
        if buttons && matches!(k.code, KeyCode::Left | KeyCode::Right) {
            let items = self.items();
            let i = self.focus;
            let next = if k.code == KeyCode::Right { i + 1 } else { i.saturating_sub(1) };
            if items.get(next).is_some_and(|x| matches!(x, Item::Connect | Item::Scan | Item::Keyboard | Item::Skip)) {
                self.focus = next;
            }
            return;
        }
        if k.code == KeyCode::Enter || (k.code == KeyCode::Char(' ') && buttons) {
            match item {
                Item::Nets => {
                    if self.net().is_some_and(|n| n.secure()) {
                        self.focus_on(Item::Field(Field::WifiPassword));
                    } else {
                        self.connect();
                    }
                }
                Item::Field(_) | Item::Connect => self.connect(),
                Item::Scan => {
                    if !self.wifi_busy {
                        self.scan();
                    }
                }
                // The Wi-Fi password is typed with this keyboard.
                // Not during Connect: its result decides the next page.
                Item::Keyboard if !self.wifi_busy => self.open_pick(2, true),
                Item::Skip if !self.wifi_busy => self.goto(PAGE_ACCOUNT),
                _ => {}
            }
            return;
        }
        if self.move_focus(&k) {
            return;
        }
        if let Item::Field(f) = item {
            self.edit(f, &k);
        }
    }

    fn connect(&mut self) {
        if self.wifi_busy {
            return;
        }
        let (Some(iface), Some(net)) = (self.w.wifi_iface.clone(), self.net().cloned()) else { return };
        if net.secure() && self.wifi_password.is_empty() {
            self.error = tr("Enter the password of the network.");
            self.focus_on(Item::Field(Field::WifiPassword));
            return;
        }
        self.error.clear();
        self.wifi_busy = true;
        self.wifi_status = fill(&tr("Connecting to {}…"), &[&net.ssid]).replace('…', self.g.more);
        wizard::spawn_connect(&self.w.tx, iface, net, self.wifi_password.clone(), self.w.dry_run);
    }

    fn open_pick(&mut self, n: usize, keyboard_only: bool) {
        self.w.region_open();
        self.pick = n;
        self.pick_back = if keyboard_only { PAGE_WIFI } else { PAGE_ACCOUNT };
        self.search.clear();
        self.cursor[Field::Search as usize] = 0;
        self.w.list(n).filter("");
        self.pick_sel = usize::try_from(self.w.list(n).current()).unwrap_or(0);
        self.page = PAGE_REGION;
        self.focus = 0;
    }

    fn close_pick(&mut self) {
        self.page = self.pick_back;
        self.focus_on(if self.pick_back == PAGE_WIFI { Item::Keyboard } else { Item::Pick(self.pick) });
    }

    fn key_pick(&mut self, k: KeyEvent) {
        let n = self.w.list(self.pick).shown.len();
        match k.code {
            KeyCode::Up => self.pick_sel = self.pick_sel.saturating_sub(1),
            KeyCode::Down => self.pick_sel = (self.pick_sel + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => self.pick_sel = self.pick_sel.saturating_sub(10),
            KeyCode::PageDown => self.pick_sel = (self.pick_sel + 10).min(n.saturating_sub(1)),
            KeyCode::Esc => {
                self.w.region_cancel();
                self.close_pick();
            }
            KeyCode::Enter => {
                let (pick, sel) = (self.pick, self.pick_sel as i32);
                if n > 0 {
                    self.w.pick(pick, sel);
                }
                self.w.region_done(self.pick_back == PAGE_WIFI);
                self.w.region_closed();
                if pick == 2 {
                    self.keyboard_now();
                }
                self.close_pick();
            }
            _ => {
                self.edit(Field::Search, &k);
            }
        }
    }

    /// The keyboard of the Linux console follows the choice now: the passwords use it.
    /// armbian-firstlogin writes the same file again. A serial line uses the keyboard
    /// of the other side.
    fn keyboard_now(&mut self) {
        if !self.console || self.w.dry_run || !self.w.layout_changed() {
            return;
        }
        let (layout, variant) = self.w.kb_parts();
        let path = "/etc/default/keyboard";
        let old = std::fs::read_to_string(path).unwrap_or_else(|_| "XKBMODEL=\"pc105\"\nXKBOPTIONS=\"\"\nBACKSPACE=\"guess\"\n".into());
        let mut out: String = old.lines().filter(|l| !l.starts_with("XKBLAYOUT=") && !l.starts_with("XKBVARIANT=")).map(|l| format!("{l}\n")).collect();
        out.push_str(&format!("XKBLAYOUT=\"{layout}\"\nXKBVARIANT=\"{variant}\"\n"));
        if std::fs::write(path, out).is_ok() {
            let ok = Command::new("setupcon").args(["-k", "--force"]).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status();
            if ok.is_ok_and(|s| s.success()) {
                self.w.active_kb = self.w.kb.value.clone();
                return;
            }
            // The file as before: a later setupcon must not load the layout that failed.
            let _ = std::fs::write(path, &old);
        }
        self.error = fill(&tr("Cannot load the keyboard layout {}. The keyboard stays as it is."), &[&self.w.kb.label()]);
        // The selection as the keyboard is.
        self.w.kb.value = self.w.active_kb.clone();
    }

    fn apply(&mut self) {
        if let Err(e) = self.w.check() {
            self.error = e;
            return;
        }
        self.error.clear();
        let vars = self.w.preset_vars();
        self.page = PAGE_APPLY;
        self.log.clear();
        if self.w.dry_run {
            let out = wizard::DRY_RUN_OUT;
            match wizard::write_preset(out, &vars) {
                Ok(()) => {
                    self.log.push(fill(&tr("Dry run. Written to {}:"), &[out]));
                    self.log.extend(wizard::dry_run_lines(&vars));
                }
                Err(e) => self.log.push(fill(&tr("Cannot write {}: {}"), &[out, &e.to_string()])),
            }
            self.progress = 1.0;
            self.apply = Apply::Done;
            return;
        }
        if let Err(e) = wizard::write_preset(&self.preset_path, &vars) {
            self.log.push(fill(&tr("Cannot write {}: {}"), &[&self.preset_path, &e.to_string()]));
            self.apply = Apply::Failed;
            return;
        }
        self.apply = Apply::Running;
        self.progress = 0.05;
        let (tx, rx) = channel();
        self.apply_rx = Some(rx);
        let firstlogin = self.firstlogin.clone();
        std::thread::spawn(move || {
            let r = wizard::run_firstlogin(&firstlogin, |p, l| {
                let _ = tx.send(ApplyMsg::Line(p, l.to_string()));
            });
            let _ = tx.send(ApplyMsg::End(r));
        });
    }

    fn key_apply(&mut self, k: KeyEvent) {
        if k.code != KeyCode::Enter {
            return;
        }
        match self.apply {
            Apply::Running => {}
            Apply::Done => self.exit = Some(0),
            Apply::Failed => self.exit = Some(1),
        }
    }

    // Drawing.

    /// "Welcome to Armbian 26.11.2 for UEFI x86". Without a release file: "Welcome to Armbian".
    fn welcome(&self) -> String {
        match &self.release {
            (version, board) if !version.is_empty() && !board.is_empty() => fill(&tr("Welcome to {} {} for {}"), &[&self.product, version, board]),
            _ => fill(&tr("Welcome to {}"), &[&self.product]),
        }
    }

    fn page_title(&self) -> String {
        match self.page {
            PAGE_WIFI => tr("Connect to Wi-Fi"),
            PAGE_ACCOUNT => fill(&tr("Quick setup {}/{}"), &[&(self.step + 1).to_string(), "3"]),
            PAGE_REGION => tr(["Time zone", "Language", "Keyboard"][self.pick.min(2)]),
            PAGE_APPLY => match self.apply {
                Apply::Running => tr("Applying settings"),
                Apply::Done if self.w.dry_run => tr("Dry run complete"),
                Apply::Done => tr("Setup is complete"),
                Apply::Failed => tr("Setup failed"),
            },
            _ => tr("Getting ready"),
        }
    }

    fn draw(&self, f: &mut Frame) {
        let area = f.area();
        if area.width < 60 || area.height < 16 {
            f.render_widget(Paragraph::new(tr("The terminal is too small: 60x16 or more.")), area);
            return;
        }
        let g = self.g;
        // Top line: the product and the network.
        let net = if self.w.ip.is_empty() {
            Line::from(vec![Span::styled("o ", Style::default().fg(DIM)), Span::styled(tr("No network"), Style::default().fg(DIM))])
        } else {
            Line::from(vec![Span::styled("* ", Style::default().fg(OK)), Span::styled(format!("{} ", tr("Connected")), Style::default().fg(TEXT)), dim(self.w.ip.clone())])
        };
        let top = Rect { height: 1, ..area };
        // The product in the red of the Armbian logo (motd), the rest in white.
        let welcome = self.welcome();
        let bold = Style::default().fg(TEXT).add_modifier(Modifier::BOLD);
        let red = Style::default().fg(Color::Red);
        let mut spans = vec![Span::raw(" ")];
        match welcome.split_once(self.product.as_str()) {
            Some((before, after)) => {
                spans.push(Span::styled(before.to_string(), bold));
                spans.push(Span::styled(self.product.clone(), red));
                spans.push(Span::styled(after.to_string(), bold));
            }
            None => spans.push(Span::styled(welcome, bold)),
        }
        f.render_widget(Paragraph::new(Line::from(spans)), top);
        let nw = net.width() as u16 + 1;
        f.render_widget(Paragraph::new(net), Rect { x: area.width.saturating_sub(nw), width: nw, ..top });
        // Bottom line: the keys.
        let keys: Vec<Span> = match self.page {
            PAGE_REGION => {
                let mut v = vec![dim(tr("Type to search")), Span::raw("   ")];
                v.extend(hints(&[n_("Up/Down choose"), n_("Enter select"), n_("Esc cancel")]));
                v
            }
            PAGE_APPLY => vec![dim(match self.apply {
                Apply::Running => tr("The setup runs. Do not turn the device off."),
                Apply::Done if self.w.dry_run => tr("Enter: finish"),
                Apply::Done => String::new(),
                Apply::Failed => tr("Enter: the text setup asks the questions"),
            })],
            PAGE_CHECK => hints(&[n_("Ctrl-C text setup")]),
            _ => hints(&[n_("Tab/Down next"), n_("Up back"), n_("Enter select"), n_("Ctrl-C text setup")]),
        };
        let mut line = vec![Span::raw(" ")];
        line.extend(keys);
        f.render_widget(Paragraph::new(Line::from(line)), Rect { y: area.height - 1, ..top });
        // The language switch: on the right, in its own language, so that anyone finds it.
        let switch = self.switch_label();
        if !switch.is_empty() {
            let sw = switch.width() as u16 + 1;
            let (key, name) = switch.split_once(' ').unwrap_or(("", &switch));
            let line = Line::from(vec![
                Span::styled(format!("{key} "), Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
                Span::styled(name.to_string(), Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
            ]);
            f.render_widget(Paragraph::new(line), Rect { x: area.width.saturating_sub(sw), y: area.height - 1, width: sw, height: 1 });
        }

        // The page: a box in the middle of the screen, with the title in its frame.
        let cw = COL_MAX.min(area.width - 6);
        // A box with a background has no line: the title is its first line. Without a
        // background (ASCII terminals), a line shows the box, with the title in it.
        let framed = self.box_bg == Color::Reset;
        let chrome: u16 = if framed { 4 } else { 5 };
        let room = area.height - 2 - chrome;
        let h = room as usize;
        let rows = match self.page {
            PAGE_WIFI => self.rows_wifi(cw as usize),
            PAGE_ACCOUNT => self.rows_account(cw as usize),
            PAGE_REGION => self.rows_pick(cw as usize, h),
            PAGE_APPLY => self.rows_apply(cw as usize, h),
            _ => self.rows_check(cw as usize),
        };
        let shown = rows.len().min(h) as u16;
        let card = Rect { x: (area.width - cw - 4) / 2, y: 1 + (area.height - 2 - shown - chrome) / 2, width: cw + 4, height: shown + chrome };
        let title = Line::from(Span::styled(format!(" {} ", self.page_title()), Style::default().fg(TEXT).add_modifier(Modifier::BOLD))).centered();
        if framed {
            f.render_widget(Block::bordered().border_set(g.border).border_style(Style::default().fg(DIM)).title(title), card);
        } else {
            f.render_widget(Block::new().style(Style::default().bg(self.box_bg)), card);
            f.render_widget(Paragraph::new(title), Rect { y: card.y + 1, height: 1, ..card });
        }
        // Scroll so that the focused line shows.
        let at = rows.iter().position(|r| r.focus).unwrap_or(0);
        let top_row = if rows.len() <= h { 0 } else { at.saturating_sub(h - 1).min(rows.len() - h) };
        let top_row = if at < top_row { at } else { top_row };
        let body = Rect { x: card.x + 2, y: card.y + chrome - 2, width: cw, height: shown };
        for (i, r) in rows.iter().skip(top_row).take(h).enumerate() {
            let rect = Rect { y: body.y + i as u16, height: 1, ..body };
            f.render_widget(Paragraph::new(r.line.clone()).style(Style::default().fg(TEXT)), rect);
            if let Some(x) = r.cursor {
                f.set_cursor_position((body.x + x, rect.y));
            }
        }
    }

    fn spinner(&self) -> &'static str {
        self.g.spin[(self.start.elapsed().as_millis() / 150 % 4) as usize]
    }

    fn rows_check(&self, w: usize) -> Vec<Row> {
        vec![Row::text(center(&format!("{} {}", self.spinner(), tr("Checking the network…").replace('…', self.g.more)), w))]
    }

    /// The line under the title in the frame.
    /// The width of the label column: the longest label in this language, and room for
    /// the indent and a space.
    fn label_w(&self) -> usize {
        let labels = ["Username", "Password", "Confirm password", "Full name", "Local username", "Time zone", "Language", "Shell", "Keyboard", "Search"];
        let custom = format!("{} {}", self.g.closed, tr("Customize"));
        let longest = labels.iter().map(|l| tr(l).width() + 2).chain([custom.width()]).max().unwrap_or(16);
        (longest + 2).clamp(12, 30)
    }

    fn subtitle(&self, rows: &mut Vec<Row>, w: usize, sub: &str) {
        if !sub.is_empty() {
            rows.push(Row::text(dim(center(sub, w))));
            rows.push(Row::blank());
        }
    }

    /// A text field: label, then "[text]". The cursor shows in the focused field.
    fn field(&self, label: &str, f: Field, indent: usize, w: usize, placeholder: &str) -> Row {
        let focus = self.focused() == Some(Item::Field(f));
        let text = match f {
            Field::Account => &self.w.form.account,
            Field::RealName => &self.w.form.realname,
            Field::Username => &self.w.form.username,
            Field::Password => &self.w.form.password,
            Field::Password2 => &self.w.form.password2,
            Field::WifiPassword => &self.wifi_password,
            Field::Search => &self.search,
        };
        let mask = matches!(f, Field::Password | Field::Password2 | Field::WifiPassword);
        let chars: Vec<char> = if mask { text.chars().map(|_| '*').collect() } else { text.chars().collect() };
        let lw = if label.is_empty() { 0 } else { self.label_w() - indent };
        let fw = w.saturating_sub(indent + lw + 2).max(4);
        let cur = self.cursor[f as usize].min(chars.len());
        let start = cur.saturating_sub(fw - 1);
        let shown: String = chars[start..chars.len().min(start + fw)].iter().collect();
        let bracket = if focus { Style::default().fg(ACCENT).add_modifier(Modifier::BOLD) } else { Style::default().fg(FAINT) };
        let label_style = if focus { Style::default().fg(ACCENT) } else { Style::default() };
        let value = if shown.is_empty() && !focus { faint(pad(placeholder, fw)) } else { Span::raw(pad(&shown, fw)) };
        let line = Line::from(vec![
            Span::raw(" ".repeat(indent)),
            Span::styled(pad(label, lw), label_style),
            Span::styled("[", bracket),
            value,
            Span::styled("]", bracket),
        ]);
        let cursor = focus.then_some((indent + lw + 1 + cur - start) as u16);
        Row { line, focus, cursor }
    }

    /// A row that opens a list or toggles a value.
    fn choice(&self, label: &str, value: Line<'static>, item: Item, indent: usize) -> Row {
        let focus = self.focused() == Some(item);
        let marker = if focus { Span::styled("> ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)) } else { Span::raw("  ") };
        let label_style = if focus { Style::default().fg(ACCENT).add_modifier(Modifier::BOLD) } else { Style::default() };
        // Without an indent there is no room for the marker: the color shows the focus.
        let lead = if indent >= 2 { vec![Span::raw(" ".repeat(indent - 2)), marker] } else { vec![] };
        let mut spans = lead;
        spans.push(Span::styled(pad(label, self.label_w() - indent), label_style));
        spans.extend(value.spans);
        Row { line: Line::from(spans), focus, cursor: None }
    }

    fn button(&self, label: &str, item: Item, enabled: bool) -> Span<'static> {
        let focus = self.focused() == Some(item);
        let style = if !enabled {
            Style::default().fg(DIM)
        } else if focus {
            Style::default().fg(Color::Black).bg(ACCENT).add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD)
        };
        Span::styled(format!("[ {label} ]"), style)
    }

    fn error_row(&self, rows: &mut Vec<Row>) {
        if !self.error.is_empty() {
            rows.push(Row::blank());
            rows.push(Row::text(Span::styled(self.error.clone(), Style::default().fg(ERR))));
        }
    }

    fn rows_account(&self, w: usize) -> Vec<Row> {
        let g = self.g;
        let (f, gv) = (&self.w.form, &self.w.git);
        if self.step > 0 {
            return self.rows_password(w);
        }
        let mut rows = vec![];
        // Customize takes the room of the title, as in the window.
        if !self.customize {
            self.subtitle(&mut rows, w, &tr("Create your account and finish the setup."));
        }
        rows.push(self.field(&tr("Username"), Field::Account, 0, w, &tr("username or @github-user")));
        let ind = " ".repeat(self.label_w());
        if !gv.title.is_empty() {
            let (mark, color) = if gv.checking {
                (self.spinner(), Color::Reset)
            } else if gv.found {
                (g.check, OK)
            } else if gv.warn {
                ("!", ERR)
            } else {
                (" ", Color::Reset)
            };
            rows.push(Row::text(vec![Span::raw(ind.clone()), Span::styled(format!("{mark} "), Style::default().fg(color)), Span::raw(gv.title.clone())]));
            if !gv.detail.is_empty() {
                for l in wrap(&gv.detail.replace("https://", ""), g.dot, w.saturating_sub(ind.len() + 2)) {
                    rows.push(Row::text(vec![Span::raw(format!("{ind}  ")), dim(l)]));
                }
            }
        } else if !self.w.account_error.is_empty() {
            rows.push(Row::text(vec![Span::raw(ind.clone()), Span::styled(self.w.account_error.clone(), Style::default().fg(ERR))]));
        } else {
            rows.push(Row::text(vec![Span::raw(ind.clone()), faint(tr("A name for a local account, or @user for GitHub."))]));
        }
        rows.push(Row::blank());
        let shell = if f.shell == "zsh" { "Zsh" } else { "Bash" };
        let summary = [shell.to_string(), self.w.locale.label(), self.w.tz.label(), self.w.kb.label()].join(g.dot);
        let open = if self.customize { g.open } else { g.closed };
        let summary = if self.customize { vec![String::new()] } else { wrap(&summary, g.dot, w.saturating_sub(self.label_w())) };
        rows.push(self.choice(&format!("{open} {}", tr("Customize")), Line::from(dim(summary[0].clone())), Item::Customize, 0));
        for l in &summary[1..] {
            rows.push(Row::text(vec![Span::raw(" ".repeat(self.label_w())), dim(l.clone())]));
        }
        if self.customize {
            rows.push(self.field(&tr("Full name"), Field::RealName, 2, w, &wizard::realname_or_username("", &f.username)));
            rows.push(self.field(&tr("Local username"), Field::Username, 2, w, ""));
            let pick = |n: usize, label: &str, value: String| self.choice(label, Line::from(vec![Span::raw(value), dim(format!("  {}", g.arrow))]), Item::Pick(n), 2);
            rows.push(pick(0, &tr("Time zone"), self.w.tz.label()));
            rows.push(pick(1, &tr("Language"), self.w.locale.label()));
            if self.w.has_zsh {
                let opt = |on: bool, name: &str| if on { Span::styled(format!("(*) {name}"), Style::default().add_modifier(Modifier::BOLD)) } else { dim(format!("( ) {name}")) };
                rows.push(self.choice(&tr("Shell"), Line::from(vec![opt(f.shell != "zsh", "Bash"), Span::raw("   "), opt(f.shell == "zsh", "Zsh")]), Item::Shell, 2));
            }
            rows.push(pick(2, &tr("Keyboard"), self.w.kb.label()));
            let check = |on: bool, text: String, item: Item| {
                let focus = self.focused() == Some(item);
                let marker = if focus { Span::styled("> ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)) } else { Span::raw("  ") };
                let style = if focus { Style::default().fg(ACCENT) } else { Style::default() };
                // A long text wraps under itself, after the box.
                let lines = wrap(&text, " ", w.saturating_sub(6));
                let mut out = vec![Row { line: Line::from(vec![marker, Span::styled(format!("[{}] {}", if on { "x" } else { " " }, lines[0]), style)]), focus, cursor: None }];
                for l in &lines[1..] {
                    out.push(Row { line: Line::from(vec![Span::raw("      "), Span::styled(l.clone(), style)]), focus, cursor: None });
                }
                out
            };
            if self.items().contains(&Item::ImportKeys) {
                let n = gv.keys;
                rows.extend(check(f.import_keys, fill(&trn("Import {n} SSH key from {}", "Import {n} SSH keys from {}", n as u64), &[&gv.keys_url]), Item::ImportKeys));
            }
            if self.items().contains(&Item::ImportDotfiles) {
                rows.extend(check(f.import_dotfiles, fill(&tr("Apply dotfiles from {}"), &[gv.dotfiles_url.trim_start_matches("https://")]), Item::ImportDotfiles));
            }
        }
        rows.push(Row::blank());
        let next = self.button(&format!("{} {}", tr("Next"), g.arrow), Item::Next, self.w.can_apply);
        let label = next.content.width();
        rows.push(Row { line: Line::from(vec![Span::raw(" ".repeat(w.saturating_sub(label) / 2)), next]), focus: self.focused() == Some(Item::Next), cursor: None });
        self.error_row(&mut rows);
        rows
    }

    /// Steps 2 and 3: the password, then the password again.
    fn rows_password(&self, w: usize) -> Vec<Row> {
        let g = self.g;
        let mut rows = vec![];
        let (sub, label, field) = if self.step == 1 {
            (tr("Choose a password."), tr("Password"), Field::Password)
        } else {
            (tr("Type the password again."), tr("Confirm password"), Field::Password2)
        };
        self.subtitle(&mut rows, w, &sub);
        rows.push(self.field(&label, field, 0, w, ""));
        let user = &self.w.form.username;
        rows.push(Row::text(vec![Span::raw(" ".repeat(self.label_w())), faint(fill(&tr("For {} and root."), &[user]))]));
        rows.push(Row::blank());
        let (next, item) = if self.step == 1 { (format!("{} {}", tr("Next"), g.arrow), Item::Next) } else { (format!("{} {}", tr("Set up"), g.arrow), Item::SetUp) };
        let back = self.button(&tr("Back"), Item::Back, true);
        let next = self.button(&next, item, true);
        let width = back.content.width() + 3 + next.content.width();
        let focus = matches!(self.focused(), Some(Item::Back | Item::Next | Item::SetUp));
        rows.push(Row { line: Line::from(vec![Span::raw(" ".repeat(w.saturating_sub(width) / 2)), back, Span::raw("   "), next]), focus, cursor: None });
        self.error_row(&mut rows);
        rows
    }

    fn rows_wifi(&self, w: usize) -> Vec<Row> {
        let mut rows = vec![];
        self.subtitle(&mut rows, w, &tr("No network cable found. Choose a wireless network."));
        let focus = self.focused() == Some(Item::Nets);
        if self.w.wifi_nets.is_empty() {
            let text = if self.wifi_busy { format!("{} {}", self.spinner(), self.wifi_status) } else { self.wifi_status.clone() };
            rows.push(Row { line: Line::from(format!("  {text}")), focus, cursor: None });
        }
        // At most 8 networks: the list scrolls around the selected one.
        let n = self.w.wifi_nets.len();
        let first = self.wifi_sel.saturating_sub(7).min(n.saturating_sub(8));
        for (i, net) in self.w.wifi_nets.iter().enumerate().skip(first).take(8) {
            let sel = i == self.wifi_sel;
            let marker = if sel && focus { Span::styled("> ", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)) } else if sel { Span::raw("> ") } else { Span::raw("  ") };
            let style = if sel && focus { Style::default().fg(ACCENT) } else { Style::default() };
            let lock = if net.secure() { String::new() } else { format!("  {}", tr("Open")) };
            rows.push(Row {
                line: Line::from(vec![marker, Span::styled(pad(&net.ssid, w.saturating_sub(16)), style), dim(format!("{:>4}%{lock}", net.signal))]),
                focus: sel && focus,
                cursor: None,
            });
        }
        rows.push(Row::blank());
        if self.items().contains(&Item::Field(Field::WifiPassword)) {
            rows.push(self.field(&tr("Password"), Field::WifiPassword, 0, w, ""));
            rows.push(Row::blank());
        }
        let b = |l: &str, i: Item, on: bool| self.button(l, i, on);
        let can = !self.wifi_busy && self.net().is_some();
        let line = Line::from(vec![
            b(&tr("Connect"), Item::Connect, can),
            Span::raw("  "),
            b(&tr("Scan"), Item::Scan, !self.wifi_busy),
            Span::raw("  "),
            b(&tr("Keyboard"), Item::Keyboard, !self.wifi_busy),
            Span::raw("  "),
            b(&tr("Skip for now"), Item::Skip, !self.wifi_busy),
        ]);
        let f = matches!(self.focused(), Some(Item::Connect | Item::Scan | Item::Keyboard | Item::Skip));
        rows.push(Row { line, focus: f, cursor: None });
        rows.push(Row::text(dim(format!("{}: {}", tr("Keyboard"), self.w.kb.label()))));
        if !self.w.wifi_nets.is_empty() && !self.wifi_status.is_empty() {
            rows.push(Row::blank());
            let spin = if self.wifi_busy { format!("{} ", self.spinner()) } else { String::new() };
            rows.push(Row::text(format!("{spin}{}", self.wifi_status)));
        }
        self.error_row(&mut rows);
        rows
    }

    fn rows_pick(&self, w: usize, h: usize) -> Vec<Row> {
        let list = match self.pick {
            0 => &self.w.tz,
            1 => &self.w.locale,
            _ => &self.w.kb,
        };
        let mut rows = vec![self.field(&tr("Search"), Field::Search, 0, w, &tr("type a part of the name"))];
        rows.push(Row::blank());
        let labels = list.rows();
        let room = h.saturating_sub(rows.len()).max(1);
        let first = self.pick_sel.saturating_sub(room / 2).min(labels.len().saturating_sub(room));
        if labels.is_empty() {
            rows.push(Row::text(dim(format!("  {}", tr("Nothing found.")))));
        }
        for (i, l) in labels.iter().enumerate().skip(first).take(room) {
            let sel = i == self.pick_sel;
            let current = list.all[list.shown[i]].value == list.value;
            let style = if sel { Style::default().fg(Color::Black).bg(ACCENT) } else { Style::default() };
            let mark = if current { "* " } else { "  " };
            rows.push(Row::text(Span::styled(pad(&format!("{mark}{l}"), w), style)));
        }
        // The search field keeps the cursor: it is the focused line.
        rows[0].focus = true;
        rows
    }

    fn rows_apply(&self, w: usize, h: usize) -> Vec<Row> {
        let mut rows = vec![];
        let sub = match self.apply {
            Apply::Running => String::new(),
            Apply::Done if self.w.dry_run => tr("Nothing changed."),
            Apply::Done => String::new(),
            Apply::Failed => tr("The text setup asks the same questions on this terminal."),
        };
        self.subtitle(&mut rows, w, &sub);
        let bw = w.saturating_sub(6);
        let done = ((self.progress.clamp(0.0, 1.0)) * bw as f32) as usize;
        let color = if matches!(self.apply, Apply::Failed) { ERR } else { ACCENT };
        let (full, empty) = self.g.bar;
        rows.push(Row::text(vec![
            Span::styled(full.repeat(done), Style::default().fg(color)),
            faint(empty.repeat(bw - done)),
            Span::raw(format!(" {:>4}%", (self.progress * 100.0) as u32)),
        ]));
        rows.push(Row::blank());
        match self.apply {
            Apply::Running => {
                if !self.step_text.is_empty() {
                    rows.push(Row::text(dim(center(&format!("{}{}", tr(self.step_text), self.g.more), w))));
                }
            }
            Apply::Done if !self.w.dry_run => {
                rows.push(Row::text(center(&fill(&tr("Your account {} is ready."), &[&self.w.form.username]), w)));
                rows.push(Row::text(dim(center(&tr("Use this account for your daily work."), w))));
                // Warnings of armbian-firstlogin, for example a reboot to finish the resize.
                for l in self.log.iter().filter(|l| ["Warning", "reboot"].iter().any(|k| l.contains(k))) {
                    rows.push(Row::text(Span::styled(l.trim().to_string(), Style::default().fg(ERR))));
                }
            }
            _ => {
                let room = h.saturating_sub(rows.len());
                for l in &self.log[self.log.len().saturating_sub(room)..] {
                    rows.push(Row::text(pad(l, w)));
                }
            }
        }
        rows
    }
}
