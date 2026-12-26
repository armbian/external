# armbian-install-gui

A graphical frontend for `armbian-install`. It copies the running system to eMMC, NVMe, SATA or USB storage.

The frontend decides nothing about disks. `armbian-install` lists the targets, offers the boot methods and does the install:

| Step | Call |
|------|------|
| Disks | `armbian-install --api detect` |
| Boot methods, file systems, dual-boot | `armbian-install --api options --target /dev/X` |
| Install | `armbian-install --target /dev/X --boot <mode> --fs <fs> [--size N \| --replace P] [--encrypt --passphrase-file /dev/stdin] --yes` |

The GUI runs as the desktop user. Each call goes through `pkexec`. The polkit action `com.armbian.install-gui` keeps the authorization, so the user types the password once. The LUKS passphrase goes on stdin: it is never written to a file.

## Build

Rust 1.85 or newer.

```sh
cargo build --release
cargo test --release
```

## Test without a disk

`ARMBIAN_INSTALLER` runs another program instead of `/usr/bin/armbian-install`, as the user, without `pkexec`. Use a script that prints the output of the calls above.

```sh
ARMBIAN_INSTALLER=./fake-install target/release/armbian-install-gui
```
