# Gaming tools: the 32-bit MangoHud and GameMode come from the i386
# architecture (deps.map), as the Steam libraries do. Enable it first.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-gaming-tools 'if omarchy-hw-x86; then
  packages+=(lib32-mangohud lib32-gamemode)
fi' 'if omarchy-hw-x86; then
  packages+=(lib32-mangohud lib32-gamemode)
  # Armbian: the 32-bit libraries come from the i386 architecture.
  if ! dpkg --print-foreign-architectures | grep -qx i386; then
    sudo dpkg --add-architecture i386
    sudo apt-get update
  fi
fi' 1
