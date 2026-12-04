# Armbian keeps its Plymouth theme and SDDM: a theme change does not write
# the colors of the upstream boot splash and greetd login screen.
. "$TRANSFORM_LIB"

replace bin/omarchy-theme-set '  omarchy-theme-set-splash
' '' 1
