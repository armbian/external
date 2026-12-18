// Calls to armbian-install. The GUI runs as the desktop user: root calls go through pkexec.
// The GUI is a frontend only. armbian-install decides what a disk offers and does the install.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

pub const INSTALLER: &str = "/usr/bin/armbian-install";
pub const LOG: &str = "/var/log/armbian-install.log";

// pkexec exit codes: the user closed the password dialog, or polkit refused.
const PKEXEC_DISMISSED: i32 = 126;
const PKEXEC_REFUSED: i32 = 127;

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub name: String,
    pub role: String,
    pub size: u64,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub id: String,
    pub desc: String,
    pub crypt: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replace {
    pub parts: Vec<String>,
    pub size: u64,
    pub fs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DualBoot {
    pub windows: String,
    pub free_mib: u64,
    pub min_new_mib: u64,
    pub max_new_mib: u64,
    pub blocker: String,
    pub replace: Vec<Replace>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub target: String,
    pub error: String,
    pub modes: Vec<Mode>,
    pub fs: Vec<String>,
    pub bitlocker: bool,
    pub dualboot: Option<DualBoot>,
}

// What to install. Maps one to one to the armbian-install command line.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub target: String,
    pub boot: String,
    pub fs: String,
    pub passphrase: Option<String>,
    pub size_gib: Option<u64>,
    pub replace: Vec<String>,
}

pub enum Event {
    Progress(u32),
    Status(String),
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

fn installer() -> Command {
    // Development: ARMBIAN_INSTALLER runs a fake armbian-install as the user, without pkexec.
    if let Some(fake) = std::env::var_os("ARMBIAN_INSTALLER") {
        return Command::new(fake);
    }
    if is_root() {
        Command::new(INSTALLER)
    } else {
        let mut c = Command::new("pkexec");
        c.arg(INSTALLER);
        c
    }
}

fn failure(code: Option<i32>, stderr: &str) -> String {
    match code {
        Some(PKEXEC_DISMISSED) | Some(PKEXEC_REFUSED) => {
            "The administrator password was not given. If no password window opened, start a polkit authentication agent in this session, then click Refresh.".into()
        }
        _ => {
            let text = stderr.trim();
            if text.is_empty() {
                format!("armbian-install failed (code {}).", code.unwrap_or(-1))
            } else {
                text.to_string()
            }
        }
    }
}

fn run(args: &[&str]) -> Result<String, String> {
    let out = installer()
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Cannot start {INSTALLER}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(failure(out.status.code(), &String::from_utf8_lossy(&out.stderr)))
    }
}

// The install targets: one record per disk from "armbian-install --api detect".
// Empty readers (size 0) are not targets.
pub fn parse_detect(text: &str) -> Vec<Disk> {
    let dash = |s: &str| if s == "-" { String::new() } else { s.trim().to_string() };
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 7 {
                return None;
            }
            let size: u64 = f[2].parse().ok()?;
            (size > 0).then(|| Disk { name: f[0].into(), role: f[1].into(), size, model: dash(f[6]) })
        })
        .collect()
}

pub fn detect() -> Result<Vec<Disk>, String> {
    run(&["--api", "detect"]).map(|t| parse_detect(&t))
}

fn str_of(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default()
}

pub fn parse_options(text: &str) -> Result<Options, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("armbian-install sent bad JSON: {e}"))?;
    let modes = v["modes"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| Mode { id: str_of(m, "id"), desc: str_of(m, "desc"), crypt: m["crypt"].as_bool().unwrap_or(false) })
                .collect()
        })
        .unwrap_or_default();
    let dualboot = v["dualboot"].is_object().then(|| {
        let d = &v["dualboot"];
        DualBoot {
            windows: str_of(d, "windows"),
            free_mib: d["free_mib"].as_u64().unwrap_or(0),
            min_new_mib: d["min_new_mib"].as_u64().unwrap_or(4096),
            max_new_mib: d["max_new_mib"].as_u64().unwrap_or(0),
            blocker: str_of(d, "blocker"),
            replace: d["replace"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|r| Replace { parts: strings(&r["parts"]), size: r["size"].as_u64().unwrap_or(0), fs: strings(&r["fs"]) })
                        .collect()
                })
                .unwrap_or_default(),
        }
    });
    Ok(Options {
        target: str_of(&v, "target"),
        error: str_of(&v, "error"),
        modes,
        fs: strings(&v["fs"]),
        bitlocker: v["bitlocker"].as_bool().unwrap_or(false),
        dualboot,
    })
}

pub fn options(target: &str) -> Result<Options, String> {
    match run(&["--api", "options", "--target", target]) {
        Ok(text) => parse_options(&text),
        // An armbian-config without "options" prints the usage of the older calls.
        Err(e) if e.contains("{detect|plan}") => {
            Err("This armbian-config is too old for the graphical installer. Update armbian-config and try again.".into())
        }
        Err(e) => Err(e),
    }
}

pub fn install_args(plan: &Plan) -> Vec<String> {
    let mut a: Vec<String> = vec!["--target".into(), plan.target.clone(), "--boot".into(), plan.boot.clone(), "--fs".into(), plan.fs.clone()];
    if let Some(gib) = plan.size_gib {
        a.extend(["--size".into(), gib.to_string()]);
    }
    if !plan.replace.is_empty() {
        a.extend(["--replace".into(), plan.replace.join(",")]);
    }
    if plan.passphrase.is_some() {
        // The passphrase comes on stdin: it is never written to a file.
        a.extend(["--encrypt".into(), "--passphrase-file".into(), "/dev/stdin".into()]);
    }
    a.push("--yes".into());
    a
}

// One line of install output: a whole number is the progress in percent.
pub fn parse_line(line: &str) -> Option<Event> {
    let line = line.trim();
    if line.is_empty() {
        None
    } else if let Ok(p) = line.parse::<u32>() {
        Some(Event::Progress(p.min(100)))
    } else {
        Some(Event::Status(line.to_string()))
    }
}

// Runs the install. Calls `on_event` for each line of output. Blocks until the end.
pub fn install(plan: &Plan, mut on_event: impl FnMut(Event)) -> Result<(), String> {
    let mut child = installer()
        .args(install_args(plan))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot start {INSTALLER}: {e}"))?;
    {
        let mut stdin = child.stdin.take().expect("stdin is piped");
        if let Some(pw) = &plan.passphrase {
            // A closed pipe is not an error here: the exit code tells the result.
            let _ = stdin.write_all(pw.as_bytes());
        }
    }
    let mut stderr = child.stderr.take().expect("stderr is piped");
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let stdout = child.stdout.take().expect("stdout is piped");
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(ev) = parse_line(&line) {
            on_event(ev);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err_reader.join().unwrap_or_default();
    if status.success() {
        Ok(())
    } else {
        Err(failure(status.code(), &err))
    }
}

// The end of the install log, for the error page. The log can be readable by root only.
pub fn log_tail(lines: usize) -> String {
    match std::fs::read_to_string(LOG) {
        Ok(text) => {
            let all: Vec<&str> = text.lines().collect();
            all[all.len().saturating_sub(lines)..].join("\n")
        }
        Err(_) => format!("See {LOG} for details."),
    }
}

pub fn reboot() {
    let _ = Command::new("systemctl").arg("reboot").spawn();
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 || v >= 100.0 {
        format!("{v:.0} {}", UNITS[u])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_skips_empty_readers_and_dashes() {
        let t = "sda\tusb\t0\t512\tusb\tfalse\tSD/MMC CRW\nnvme0n1\tnvme\t512110190592\t512\tnvme\tfalse\t-\n";
        assert_eq!(parse_detect(t), vec![Disk { name: "nvme0n1".into(), role: "nvme".into(), size: 512110190592, model: String::new() }]);
    }

    #[test]
    fn options_with_dualboot() {
        let t = r#"{"target":"/dev/nvme0n1","role":"nvme","size":1,"error":"","modes":[{"id":"uefi-dualboot","desc":"d","crypt":true},{"id":"sd","desc":"s","crypt":false}],
            "fs":["ext4","btrfs"],"bitlocker":false,"dualboot":{"windows":"/dev/nvme0n1p3","free_mib":2048,"min_new_mib":5000,"max_new_mib":9000,"blocker":"",
            "replace":[{"parts":["/dev/nvme0n1p5","/dev/nvme0n1p6"],"size":34359738368,"fs":["ext4"]}]}}"#;
        let o = parse_options(t).unwrap();
        assert_eq!(o.modes.len(), 2);
        assert!(o.modes[0].crypt && !o.modes[1].crypt);
        assert_eq!(o.fs, vec!["ext4", "btrfs"]);
        let d = o.dualboot.unwrap();
        assert_eq!((d.min_new_mib, d.max_new_mib), (5000, 9000));
        assert_eq!(d.replace[0].parts, vec!["/dev/nvme0n1p5", "/dev/nvme0n1p6"]);
    }

    #[test]
    fn options_without_dualboot() {
        let o = parse_options(r#"{"target":"/dev/sda","error":"in use","modes":[],"fs":["ext4"],"bitlocker":true,"dualboot":null}"#).unwrap();
        assert_eq!(o.error, "in use");
        assert!(o.bitlocker && o.dualboot.is_none());
    }

    #[test]
    fn args_for_encrypted_dualboot() {
        let p = Plan {
            target: "/dev/nvme0n1".into(),
            boot: "uefi-dualboot".into(),
            fs: "btrfs".into(),
            passphrase: Some("x".into()),
            size_gib: Some(64),
            replace: vec![],
        };
        assert_eq!(
            install_args(&p).join(" "),
            "--target /dev/nvme0n1 --boot uefi-dualboot --fs btrfs --size 64 --encrypt --passphrase-file /dev/stdin --yes"
        );
    }

    #[test]
    fn args_for_replace() {
        let p = Plan {
            target: "/dev/sda".into(),
            boot: "uefi-dualboot".into(),
            fs: "ext4".into(),
            replace: vec!["/dev/sda5".into(), "/dev/sda6".into()],
            ..Default::default()
        };
        assert_eq!(install_args(&p).join(" "), "--target /dev/sda --boot uefi-dualboot --fs ext4 --replace /dev/sda5,/dev/sda6 --yes");
    }

    #[test]
    fn lines() {
        assert!(matches!(parse_line("42"), Some(Event::Progress(42))));
        assert!(matches!(parse_line("Done."), Some(Event::Status(s)) if s == "Done."));
        assert!(parse_line("  ").is_none());
    }

    #[test]
    fn sizes() {
        assert_eq!(human_size(512110190592), "512 GB");
        assert_eq!(human_size(32010928128), "32.0 GB");
    }
}
