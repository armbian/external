# Armbian keeps its Plymouth theme and SDDM: a theme change and the first
# run do not write the colors of the upstream boot splash and greetd login
# screen. debian/rules does not install the splash commands.
. "$TRANSFORM_LIB"

replace bin/omarchy-theme-set '  omarchy-theme-set-splash
' '' 1
replace bin/omarchy-provision-first-run 'omarchy-theme-set-splash || log_first_run "Could not color the boot splash, login screen, and shutdown icon"
' '' 1
