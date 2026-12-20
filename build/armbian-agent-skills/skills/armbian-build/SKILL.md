---
name: armbian-build
description: Build Armbian OS images, kernels and u-boot with the Armbian build framework (github.com/armbian/build). Use when the user asks to build or customize an image, for example "Build desktop image for Orangepi 5".
---

# Armbian image builds

The Armbian build framework makes images for more than 400 boards. One command
makes one image.

## Check the host first

A build needs:

- An x86_64 or arm64 machine. A fast PC or server is best. A small board is very slow.
- Docker. `compile.sh` runs the build in a container. Check with `docker info`.
- About 50 GB of free disk, and a network connection.
- Time: 30 minutes to several hours. The first build downloads toolchains and caches.

If the host does not have these, tell the user. Do not start the build.

## Get the framework

```
git clone --depth=1 https://github.com/armbian/build
cd build
```

## Turn the request into parameters

Find each value in the repository. Do not guess.

| Parameter | Where to find it |
|---|---|
| `BOARD` | File name in `config/boards/`, without the extension. `.conf`: supported. `.csc`: community. `.tvb`: TV box. `.eos`: end of support, do not build. Match the user's words with `grep -il '<words>' config/boards/*` and with `BOARD_NAME=` in the files. |
| `BRANCH` | `KERNEL_TARGET=` in the board file, for example `current,edge,vendor`. `vendor`: the board vendor kernel, best hardware support (video, NPU). `current`: LTS mainline. `edge`: newest mainline. |
| `RELEASE` | `config/distributions/<release>/support`. Use `supported`: today `trixie` (Debian), `noble` and `resolute` (Ubuntu). |
| `DESKTOP_ENVIRONMENT` | A file name in `tools/modules/desktops/yaml/` of https://github.com/armbian/configng, without `.yaml`, for example `gnome`, `kde-plasma`, `xfce`. The build reads this list from configng. |
| `DESKTOP_TIER` | `minimal`, `mid` or `full`. |

Several boards can match the user's words. Example: "Orangepi 5" matches
`orangepi5`, `orangepi5-plus`, `orangepi5-max`, `orangepi5-ultra`, `orangepi5b`
and `orangepi5pro`. Ask the user if the words do not select one board.

Ask the user for missing choices. If the user wants the defaults, use:
the first `vendor` or `current` branch in `KERNEL_TARGET`, `RELEASE=trixie`,
`DESKTOP_ENVIRONMENT=gnome`, `DESKTOP_TIER=mid`.

## Build

Desktop image:

```
./compile.sh build BOARD=orangepi5 BRANCH=vendor RELEASE=trixie \
  BUILD_DESKTOP=yes BUILD_MINIMAL=no DESKTOP_ENVIRONMENT=gnome DESKTOP_TIER=mid \
  KERNEL_CONFIGURE=no
```

Server image (no desktop): `BUILD_DESKTOP=no BUILD_MINIMAL=no`. Minimal image: `BUILD_DESKTOP=no BUILD_MINIMAL=yes`.

Other targets:

- Kernel packages only: `./compile.sh kernel BOARD=<board> BRANCH=<branch>`
- U-boot only: `./compile.sh uboot BOARD=<board> BRANCH=<branch>`

Without all parameters, `compile.sh` opens dialog boxes. You cannot use them.
Always give all parameters.

## Run and report

- Run the build in the background. Send its output to a log file. Report progress from the log.
- The image goes to `output/images/` as `Armbian-*.img` (or `.img.xz`).
- Logs go to `output/logs/`. On a failure, read the newest log and show the error lines.
- Write the image to an SD card or USB disk with `armbian-imager`, or with `dd` after a check of the target device with the user.

## Reference

- Build documentation: https://docs.armbian.com/Developer-Guide_Build-Preparation/
- Build switches: https://docs.armbian.com/Developer-Guide_Build-Switches/
- Build commands: https://docs.armbian.com/Developer-Guide_Build-Commands/
