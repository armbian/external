//! Copy this system to another drive, after the setup: `armbian-install clone`
//! (armbian-config). The copy is the boot media as it is, up to the end of its last
//! partition, so it must still be small: the build defers the root filesystem resize
//! (/root/.defer_rootfs_resize) until the wizard decides.
//!
//! The first supported systems are UEFI ones: the copy holds the EFI partition with the
//! fallback boot loader, so the firmware starts it without a boot entry.
//!
//! A live ISO cannot be copied: its media is not an installed system. There the wizard
//! installs: `armbian-install --target` makes new partitions and copies the files.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// A copy runs. A stop signal must not end the wizard before the copy ends.
pub static COPYING: AtomicBool = AtomicBool::new(false);
/// A stop signal came during the copy: the wizard ends after it.
pub static STOPPED: AtomicBool = AtomicBool::new(false);

/// Written by the build (armbian-firstrun-gui extension). Removed when the resize may run.
pub const DEFER_FLAG: &str = "/root/.defer_rootfs_resize";
/// armbian-firstlogin keeps the resize deferred with this preset.
pub const DEFER_VAR: &str = "PRESET_DEFER_ROOTFS_RESIZE";
const INSTALL: &str = "armbian-install";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// "/dev/nvme0n1"
    pub dev: String,
    /// "Samsung SSD 980 · 500 GB · /dev/nvme0n1"
    pub label: String,
}

/// A size for people: GB with one decimal under 100.
pub fn size_text(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb < 100.0 {
        format!("{:.1} GB", gb)
    } else {
        format!("{:.0} GB", gb)
    }
}

/// The drives from `armbian-install --api detect` (TSV: name role size sector bus rota
/// model) that hold `need` bytes. USB drives count too: a board can boot from one USB drive
/// and install to another. armbian-install leaves out the boot media.
pub fn parse_targets(detect: &str, need: u64) -> Vec<Target> {
    detect
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 7 {
                return None;
            }
            let size: u64 = f[2].parse().ok()?;
            if size < need || need == 0 {
                return None;
            }
            let dev = format!("/dev/{}", f[0]);
            let model = f[6].trim();
            let kind = match f[1] {
                "nvme" => "NVMe",
                "mmc" => "eMMC",
                "sata" => "SATA",
                "ufs" => "UFS",
                "usb" => "USB",
                _ => "disk",
            };
            let name = if model.is_empty() || model == "-" { kind } else { model };
            Some(Target { label: format!("{name} · {} · {dev}", size_text(size)), dev })
        })
        .collect()
}

fn output(args: &[&str]) -> Option<String> {
    let o = Command::new(INSTALL).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn scan() -> Vec<Target> {
    if !Path::new(DEFER_FLAG).exists() {
        return vec![];
    }
    let need = if live() {
        live_size()
    } else {
        if !clone_supported() {
            return vec![];
        }
        // An armbian-install without the clone mode answers with an error: no offer.
        output(&["--api", "clone-size"]).and_then(|s| s.trim().parse::<u64>().ok())
    };
    let Some(need) = need else { return vec![] };
    output(&["--api", "detect"]).map(|d| parse_targets(&d, need)).unwrap_or_default()
}

fn efi() -> bool {
    Path::new("/sys/firmware/efi").exists()
}

/// The build sets INSTALL_CLONE_SUPPORTED per family in /etc/armbian-release.
/// The first-login preset overrides it. Older images do not have it: there the
/// copy is offered on UEFI.
fn clone_supported() -> bool {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    supported(&read(crate::wizard::PRESET), &read("/etc/armbian-release"), efi())
}

fn supported(preset: &str, release: &str, efi: bool) -> bool {
    const KEY: &str = "INSTALL_CLONE_SUPPORTED";
    match release_value(preset, KEY).or_else(|| release_value(release, KEY)) {
        Some(v) => v == "yes",
        None => efi,
    }
}

/// The value of KEY in a KEY=value file, without quotes.
fn release_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix(key)?.strip_prefix('='))
        .last()
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\''))
}

/// A live ISO: `/` is an overlay over the squashfs of the boot media.
pub fn live() -> bool {
    static LIVE: OnceLock<bool> = OnceLock::new();
    *LIVE.get_or_init(|| {
        let fs = Command::new("findmnt").args(["-no", "FSTYPE", "/"]).output().ok();
        let fs = fs.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        fs == "overlay" && Path::new("/run/live/medium").exists()
    })
}

/// The smallest install target on a live ISO: the files, a quarter more, and 2 GB for
/// the boot partitions.
fn live_size() -> Option<u64> {
    let o = Command::new("du").args(["-sxb", "/"]).stderr(Stdio::null()).output().ok()?;
    install_size(&String::from_utf8_lossy(&o.stdout))
}

fn install_size(du: &str) -> Option<u64> {
    let used: u64 = du.split_whitespace().next()?.parse().ok()?;
    (used > 0).then(|| used + used / 4 + 2_000_000_000)
}

static TARGETS: OnceLock<Vec<Target>> = OnceLock::new();

/// Find the drives in the background, at the start: the answer is ready at the end.
pub fn probe() {
    std::thread::spawn(|| {
        TARGETS.get_or_init(scan);
    });
}

/// The drives that the wizard offers. Empty: no copy, the wizard ends as before.
pub fn targets() -> &'static [Target] {
    TARGETS.get_or_init(scan)
}

/// The disk of the running system, for people: "/dev/sda · 16.0 GB".
pub fn source_label() -> String {
    let out = |cmd: &str, args: &[&str]| {
        Command::new(cmd).args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    };
    let part = out("findmnt", &["-no", "SOURCE", "--nofsroot", "/"]);
    // The first disk up the tree: also through LUKS and LVM, as armbian-install does.
    let tree = out("lsblk", &["-nrso", "NAME,TYPE", &part]);
    let disk = disk_of(&tree);
    if disk.is_empty() {
        return String::new();
    }
    let size = out("lsblk", &["-bndo", "SIZE", &format!("/dev/{disk}")]).parse::<u64>().map(size_text).unwrap_or_default();
    if size.is_empty() {
        format!("/dev/{disk}")
    } else {
        format!("/dev/{disk} · {size}")
    }
}

/// The disk in `lsblk -nrso NAME,TYPE` output: the device and its parents.
fn disk_of(tree: &str) -> String {
    tree.lines().find_map(|l| l.strip_suffix(" disk")).unwrap_or("").to_string()
}

/// Copy to `dev`. `progress`: 0 to 1. Ok: the seconds of the copy. Err: the end of the
/// output of armbian-install.
pub fn run(dev: &str, mut progress: impl FnMut(f32)) -> Result<u64, String> {
    COPYING.store(true, Ordering::SeqCst);
    let start = std::time::Instant::now();
    let r = copy(dev, &mut progress);
    COPYING.store(false, Ordering::SeqCst);
    r.map(|()| start.elapsed().as_secs())
}

/// The drive at `dev` must still be the listed one: a USB drive can change
/// after the scan. The same device, model and size.
fn still_listed(dev: &str, listed: &[Target], fresh: &[Target]) -> bool {
    let Some(t) = listed.iter().find(|t| t.dev == dev) else { return false };
    fresh.iter().any(|f| f.dev == dev && f.label == t.label)
}

fn copy(dev: &str, progress: &mut impl FnMut(f32)) -> Result<(), String> {
    // Scan again just before the erase.
    if !still_listed(dev, targets(), &scan()) {
        return Err(format!("{dev} is not the listed drive any more. Check the drives, then start the copy again."));
    }
    let mut cmd = Command::new(INSTALL);
    if live() {
        // The installed system must not keep the resize deferred.
        let _ = std::fs::remove_file(DEFER_FLAG);
        let boot = if efi() { "uefi" } else { "bios" };
        cmd.args(["--target", dev, "--boot", boot, "--fs", "ext4", "--yes"]);
    } else {
        cmd.args(["clone", "--target", dev, "--progress", "--yes"]);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // A stop of the wizard service signals all its processes. The copy ignores SIGTERM
    // and SIGHUP: the wizard waits for its end. A half-written drive does not start.
    // SAFETY: signal() is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            nix::libc::signal(nix::libc::SIGTERM, nix::libc::SIG_IGN);
            nix::libc::signal(nix::libc::SIGHUP, nix::libc::SIG_IGN);
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|e| format!("{INSTALL}: {e}"))?;
    let mut err = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = err.as_mut() {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Ok(p) = line.trim().parse::<f32>() {
                progress((p / 100.0).clamp(0.0, 1.0));
            }
        }
    }
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    let text = errors.join().unwrap_or_default();
    if ok {
        Ok(())
    } else {
        let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        Err(tail[tail.len().saturating_sub(6)..].join("\n"))
    }
}

/// Keep running from this media: the deferred resize runs now. A live ISO has no resize.
pub fn keep() {
    if live() {
        return;
    }
    let _ = std::fs::remove_file(DEFER_FLAG);
    let _ = Command::new("systemctl").args(["--no-block", "restart", "armbian-resize-filesystem"]).status();
}

/// Written by armbian-nvidia-autodetect (build/extensions/nvidia.sh): remove the
/// NVIDIA driver at shutdown. The copy removes it at its own first shutdown.
const NVIDIA_MARK: &str = "/var/lib/armbian/nvidia-remove";

/// Written by armbian-firstlogin: the desktop units that start when the wizard ends.
const START_LATER: &str = "/run/armbian-firstrun-gui.start-later";

/// After a copy only. This media skips the NVIDIA removal: the copy does it.
/// No desktop starts: the system powers off. False: systemctl failed.
pub fn poweroff() -> bool {
    let _ = std::fs::remove_file(NVIDIA_MARK);
    let _ = std::fs::remove_file(START_LATER);
    Command::new("systemctl").arg("poweroff").stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DETECT: &str = "nvme0n1\tnvme\t500107862016\t512\tnvme\tfalse\tSamsung SSD 980\n\
sda\tusb\t64000000000\t512\tusb\tfalse\tSanDisk\n\
mmcblk0\tmmc\t31268536320\t512\t-\tfalse\t-\n\
sdb\tsata\t1000000000\t512\tsata\ttrue\tSmall\n";

    #[test]
    fn targets_hold_the_copy() {
        let t = parse_targets(DETECT, 2_000_000_000);
        let devs: Vec<&str> = t.iter().map(|t| t.dev.as_str()).collect();
        assert_eq!(devs, ["/dev/nvme0n1", "/dev/sda", "/dev/mmcblk0"]);
        assert_eq!(t[0].label, "Samsung SSD 980 · 500 GB · /dev/nvme0n1");
        assert_eq!(t[1].label, "SanDisk · 64.0 GB · /dev/sda");
        // No model: the kind of drive.
        assert_eq!(t[2].label, "eMMC · 31.3 GB · /dev/mmcblk0");
        assert_eq!(parse_targets("sdc\tusb\t64000000000\t512\tusb\ttrue\t-\n", 1)[0].label, "USB · 64.0 GB · /dev/sdc");
    }

    #[test]
    fn a_changed_drive_is_not_the_listed_one() {
        let listed = parse_targets(DETECT, 2_000_000_000);
        assert!(still_listed("/dev/sda", &listed, &listed));
        // Another drive on the same device: other model and size.
        let other = parse_targets("sda\tusb\t32000000000\t512\tusb\ttrue\tKingston\n", 1);
        assert!(!still_listed("/dev/sda", &listed, &other));
        // The drive is gone.
        assert!(!still_listed("/dev/sda", &listed, &[]));
        // Not in the list.
        assert!(!still_listed("/dev/sdz", &listed, &listed));
    }

    #[test]
    fn release_value_reads_the_key() {
        let r = "# PLEASE DO NOT EDIT THIS FILE\nBOARD=uefi-x86\nINSTALL_CLONE_SUPPORTED=yes\nVENDOR=\"Armbian\"\n";
        assert_eq!(release_value(r, "INSTALL_CLONE_SUPPORTED"), Some("yes"));
        assert_eq!(release_value(r, "VENDOR"), Some("Armbian"));
        assert_eq!(release_value(r, "BOARD_NAME"), None);
        // A longer key with the same start is not the key.
        assert_eq!(release_value("INSTALL_CLONE_SUPPORTED_X=yes\n", "INSTALL_CLONE_SUPPORTED"), None);
    }

    #[test]
    fn the_preset_overrides_the_release() {
        let yes = "INSTALL_CLONE_SUPPORTED=yes\n";
        let no = "INSTALL_CLONE_SUPPORTED=no\n";
        assert!(supported("", yes, false));
        assert!(!supported("", no, true));
        assert!(!supported(no, yes, true));
        assert!(supported("INSTALL_CLONE_SUPPORTED='yes'\n", no, false));
        // No key anywhere: an older image, UEFI decides.
        assert!(supported("PRESET_USER_NAME=x\n", "BOARD=x\n", true));
        assert!(!supported("", "", false));
    }

    #[test]
    fn no_size_no_targets() {
        assert!(parse_targets(DETECT, 0).is_empty());
        assert!(parse_targets("", 1).is_empty());
        assert!(parse_targets("short\tline", 1).is_empty());
    }

    #[test]
    fn disk_through_luks() {
        assert_eq!(disk_of("armbian-root crypt\nvda3 part\nvda disk\n"), "vda");
        assert_eq!(disk_of("nvme0n1p2 part\nnvme0n1 disk\n"), "nvme0n1");
        assert_eq!(disk_of(""), "");
    }

    #[test]
    fn live_install_size() {
        assert_eq!(install_size("8000000000\t/\n"), Some(12_000_000_000));
        assert_eq!(install_size(""), None);
        assert_eq!(install_size("0\t/\n"), None);
    }

    #[test]
    fn sizes() {
        assert_eq!(size_text(16_000_000_000), "16.0 GB");
        assert_eq!(size_text(500_107_862_016), "500 GB");
    }
}
