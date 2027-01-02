// Armbian desktop installer: a graphical frontend for armbian-install.
// The UI is ui/app.slint. Calls to armbian-install are in backend.rs.

mod backend;

use backend::{Disk, Event, Options, Plan};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

#[derive(Default)]
struct State {
    disks: Vec<Disk>,
    options: Option<Options>,
    installing: bool,
}

// UI state. Slint callbacks run on the UI thread only.
thread_local! {
    static STATE: Rc<RefCell<State>> = Rc::new(RefCell::new(State::default()));
}

fn choices(items: Vec<(String, String)>) -> ModelRc<Choice> {
    ModelRc::new(VecModel::from(
        items.into_iter().map(|(t, d)| Choice { title: t.into(), detail: d.into() }).collect::<Vec<_>>(),
    ))
}

fn strings(items: &[String]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.iter().map(SharedString::from).collect::<Vec<_>>()))
}

fn role_name(role: &str) -> &'static str {
    match role {
        "nvme" => "NVMe",
        "mmc" => "SD / eMMC",
        "ufs" => "UFS",
        "usb" => "USB",
        "sata" => "SATA",
        _ => "Disk",
    }
}

fn disk_title(d: &Disk) -> String {
    let model = if d.model.is_empty() { role_name(&d.role).to_string() } else { d.model.clone() };
    format!("{model} — {}", backend::human_size(d.size))
}

fn mode_title(id: &str) -> &'static str {
    match id {
        "uefi" => "Erase the disk and install (UEFI)",
        "bios" => "Erase the disk and install (BIOS)",
        "uefi-dualboot" => "Install next to Windows",
        "emmc" => "Full install to this disk",
        "native" => "Full install to this disk",
        "standalone" => "Full install, keep the current bootloader",
        "spi" => "Start from the on-board SPI flash",
        "mtd" => "Write the bootloader to SPI flash",
        "sd" => "Keep starting from the current media",
        "split-emmc" => "Start from the eMMC",
        "ufs" => "Full install to UFS",
        _ => "Install",
    }
}

fn system_name() -> String {
    let text = std::fs::read_to_string("/etc/armbian-release").unwrap_or_default();
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .map(|v| v.trim_matches('"').to_string())
            .unwrap_or_default()
    };
    let (board, version) = (get("BOARD_NAME"), get("VERSION"));
    match (board.is_empty(), version.is_empty()) {
        (true, _) => String::new(),
        (false, true) => board,
        (false, false) => format!("{board} — Armbian {version}"),
    }
}

fn selected<T: Clone>(v: &[T], i: i32) -> Option<T> {
    usize::try_from(i).ok().and_then(|i| v.get(i).cloned())
}

fn load_disks(ui: &AppWindow) {
    ui.set_busy(true);
    ui.set_busy_text("Looking for disks…".into());
    ui.set_error("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = backend::detect();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_busy(false);
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                match result {
                    Ok(disks) => {
                        let items = disks.iter().map(|d| (disk_title(d), format!("/dev/{} · {}", d.name, role_name(&d.role)))).collect();
                        ui.set_disks(choices(items));
                        ui.set_disk(if disks.len() == 1 { 0 } else { -1 });
                        s.disks = disks;
                    }
                    Err(e) => {
                        ui.set_error(e.into());
                        ui.set_disks(choices(vec![]));
                        s.disks.clear();
                    }
                }
            });
        });
    });
}

fn load_options(ui: &AppWindow) {
    let Some(disk) = STATE.with(|s| selected(&s.borrow().disks, ui.get_disk())) else { return };
    ui.set_busy(true);
    ui.set_busy_text("Reading the disk…".into());
    ui.set_error("".into());
    ui.set_disk_note("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = backend::options(&format!("/dev/{}", disk.name));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_busy(false);
            match result {
                Err(e) => ui.set_error(e.into()),
                Ok(o) if !o.error.is_empty() => ui.set_disk_note(o.error.clone().into()),
                Ok(o) if o.modes.is_empty() => {
                    ui.set_disk_note("This device cannot start from this disk. Pick another disk.".into())
                }
                Ok(o) => {
                    let items = o.modes.iter().map(|m| (mode_title(&m.id).to_string(), m.desc.clone())).collect();
                    ui.set_modes(choices(items));
                    ui.set_mode(0);
                    let note = if o.bitlocker && o.dualboot.is_none() {
                        "Windows on this disk uses BitLocker. To keep Windows, turn off BitLocker in Windows first. The methods below erase Windows."
                    } else {
                        ""
                    };
                    ui.set_mode_note(note.into());
                    STATE.with(|s| s.borrow_mut().options = Some(o));
                    ui.set_page(Page::Method);
                }
            }
        });
    });
}

fn setup_options(ui: &AppWindow) {
    STATE.with(|s| {
        let s = s.borrow();
        let Some(o) = &s.options else { return };
        let Some(mode) = selected(&o.modes, ui.get_mode()) else { return };
        ui.set_filesystems(strings(&o.fs));
        if ui.get_fs() as usize >= o.fs.len() {
            ui.set_fs(0);
        }
        ui.set_can_encrypt(mode.crypt);
        if !mode.crypt {
            ui.set_encrypt(false);
        }
        let db = o.dualboot.as_ref().filter(|_| mode.id == "uefi-dualboot");
        ui.set_dualboot(db.is_some());
        if let Some(db) = db {
            let free = db.free_mib / 1024;
            let max = db.max_new_mib / 1024;
            let min = db.min_new_mib.div_ceil(1024);
            let mut places = vec![(
                "A new partition".to_string(),
                format!("Free space first ({free} GiB), then Windows gets smaller."),
            )];
            for r in &db.replace {
                let fs = if r.fs.is_empty() { "no file system".to_string() } else { r.fs.join(" + ") };
                places.push((
                    format!("Replace {}", r.parts.join(" and ")),
                    format!("{} · {fs} · This erases another Linux install.", backend::human_size(r.size)),
                ));
            }
            ui.set_places(choices(places));
            ui.set_place(0);
            ui.set_free_gib(free as i32);
            ui.set_min_system_gib(min as i32);
            ui.set_max_gib(max as i32);
            ui.set_size_gib(32u64.clamp(min, max.max(min)) as f32);
            ui.set_shrink_blocker(db.blocker.clone().into());
        }
    });
}

fn plan(ui: &AppWindow) -> Option<(Plan, Disk)> {
    STATE.with(|s| {
        let s = s.borrow();
        let disk = selected(&s.disks, ui.get_disk())?;
        let o = s.options.as_ref()?;
        let mode = selected(&o.modes, ui.get_mode())?;
        let mut p = Plan {
            target: o.target.clone(),
            boot: mode.id.clone(),
            fs: selected(&o.fs, ui.get_fs()).unwrap_or_else(|| "ext4".into()),
            passphrase: (ui.get_can_encrypt() && ui.get_encrypt()).then(|| ui.get_pass1().to_string()),
            ..Default::default()
        };
        if mode.id == "uefi-dualboot" {
            let db = o.dualboot.as_ref()?;
            match ui.get_place() {
                0 => p.size_gib = Some(ui.get_size_gib().round() as u64),
                i => p.replace = db.replace.get(i as usize - 1)?.parts.clone(),
            }
        }
        Some((p, disk))
    })
}

fn setup_confirm(ui: &AppWindow) {
    let Some((p, disk)) = plan(ui) else { return };
    let name = disk_title(&disk);
    let mut summary = vec![
        format!("Disk: {name} ({})", p.target),
        format!("Method: {}", mode_title(&p.boot)),
        format!("File system: {}{}", p.fs, if p.passphrase.is_some() { ", encrypted" } else { "" }),
    ];
    let (warning, label) = if !p.replace.is_empty() {
        (format!("This erases {}. Windows does not change.", p.replace.join(" and ")), "Erase and install")
    } else if let Some(gib) = p.size_gib {
        summary.push(format!("Size: {gib} GiB"));
        if ui.get_needs_shrink() {
            ("Windows gets smaller. Back up your files before you continue.".to_string(), "Shrink Windows and install")
        } else {
            ("Armbian goes to free space. Windows does not change.".to_string(), "Install")
        }
    } else if p.boot == "split-emmc" {
        (format!("This erases all data on {name} and on the eMMC."), "Erase and install")
    } else {
        (format!("This erases all data on {name}."), "Erase and install")
    };
    ui.set_summary(strings(&summary));
    ui.set_warning(warning.into());
    ui.set_confirm_label(label.into());
}

fn done_text(boot: &str) -> &'static str {
    match boot {
        "sd" => "The device still starts from the current media: keep it in place. Restart to use the new system.",
        "uefi-dualboot" => "Restart, then pick Armbian or Windows in the boot menu.",
        "uefi" | "bios" => "Remove the install media, then restart.",
        _ => "Remove the SD card or USB stick, then restart.",
    }
}

fn start_install(ui: &AppWindow) {
    let Some((p, _)) = plan(ui) else { return };
    STATE.with(|s| s.borrow_mut().installing = true);
    ui.set_page(Page::Progress);
    ui.set_progress(0.0);
    ui.set_status("Starting…".into());
    ui.set_error("".into());
    ui.set_pass1("".into());
    ui.set_pass2("".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let w = weak.clone();
        let result = backend::install(&p, move |ev| {
            let _ = w.upgrade_in_event_loop(move |ui| match ev {
                Event::Progress(n) => ui.set_progress(n as f32 / 100.0),
                Event::Status(t) => ui.set_status(t.into()),
            });
        });
        let log = if result.is_err() { backend::log_tail(30) } else { String::new() };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            STATE.with(|s| s.borrow_mut().installing = false);
            match result {
                Ok(()) => {
                    ui.set_ok(true);
                    ui.set_result(done_text(&p.boot).into());
                    ui.set_can_reboot(true);
                }
                Err(e) => {
                    ui.set_ok(false);
                    ui.set_result(e.into());
                }
            }
            ui.set_log(log.into());
            ui.set_page(Page::Done);
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!("Usage: armbian-install-gui\nGraphical frontend for {}.", backend::INSTALLER);
        return Ok(());
    }
    let ui = AppWindow::new()?;
    ui.set_system_name(system_name().into());

    let w = ui.as_weak();
    ui.on_next(move || {
        let ui = w.unwrap();
        ui.set_error("".into());
        match ui.get_page() {
            Page::Welcome => {
                ui.set_page(Page::Disk);
                load_disks(&ui);
            }
            Page::Disk => load_options(&ui),
            Page::Method => {
                setup_options(&ui);
                ui.set_page(Page::Options);
            }
            Page::Options => {
                setup_confirm(&ui);
                ui.set_page(Page::Confirm);
            }
            _ => {}
        }
    });

    let w = ui.as_weak();
    ui.on_back(move || {
        let ui = w.unwrap();
        ui.set_error("".into());
        let prev = match ui.get_page() {
            Page::Disk => Page::Welcome,
            Page::Method => Page::Disk,
            Page::Options => Page::Method,
            Page::Confirm => Page::Options,
            p => p,
        };
        ui.set_page(prev);
    });

    let w = ui.as_weak();
    ui.on_refresh(move || {
        let ui = w.unwrap();
        ui.set_disk_note("".into());
        load_disks(&ui);
    });

    let w = ui.as_weak();
    ui.on_disk_picked(move |_| w.unwrap().set_disk_note("".into()));

    let w = ui.as_weak();
    ui.on_install(move || start_install(&w.unwrap()));

    ui.on_reboot(backend::reboot);
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });

    // Closing the window must not leave a half-written disk without a word.
    ui.window().on_close_requested(|| {
        if STATE.with(|s| s.borrow().installing) {
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });

    ui.run()
}
