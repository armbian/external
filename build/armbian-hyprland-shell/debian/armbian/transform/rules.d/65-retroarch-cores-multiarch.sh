# RetroArch: Debian installs the libretro cores in the multiarch directory,
# /usr/lib/<triplet>/libretro, not /usr/lib/libretro.
. "$TRANSFORM_LIB"

replace bin/omarchy-games-retro-cores 'core_dir="/usr/lib/libretro"' 'core_dir="/usr/lib/$(uname -m)-linux-gnu/libretro"' 1
replace bin/omarchy-games-retro-install '"/usr/lib/libretro"' '"/usr/lib/$(uname -m)-linux-gnu/libretro"' 1
replace bin/omarchy-games-retro-install 'core_path="/usr/lib/libretro/' 'core_path="/usr/lib/$(uname -m)-linux-gnu/libretro/' 1
replace bin/omarchy-install-gaming-retroarch 'set_cfg libretro_directory "/usr/lib/libretro"' 'set_cfg libretro_directory "/usr/lib/$(uname -m)-linux-gnu/libretro"' 1
