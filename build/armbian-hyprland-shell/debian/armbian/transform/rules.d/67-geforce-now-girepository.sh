# GeForce NOW: NVIDIA's installer is a PyInstaller program that loads the
# system libgirepository-1.0. Arch flatpak pulls it in, Debian flatpak
# does not: install it next to flatpak.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-gaming-geforce-now 'omarchy-pkg-add flatpak
' 'omarchy-pkg-add flatpak libgirepository-1.0-1
' 1
