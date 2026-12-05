# Armbian keeps its Plymouth theme and SDDM: a theme change and the first
# run do not write the colors of the upstream boot splash and greetd login
# screen. debian/rules does not install the splash commands.
# The shell does not show the upstream logo covers at login and shutdown.
# Plymouth shows the Armbian logo.
. "$TRANSFORM_LIB"

replace bin/omarchy-theme-set '  omarchy-theme-set-splash
' '' 1
replace bin/omarchy-provision-first-run 'omarchy-theme-set-splash || log_first_run "Could not color the boot splash, login screen, and shutdown icon"
' '' 1
replace bin/omarchy-launch-shell 'if [[ ! -f $session_marker || $(<"$session_marker") != "${OMARCHY_SESSION_ID:-$HYPRLAND_INSTANCE_SIGNATURE}" ]]; then
  OMARCHY_STARTUP_COVER_IMAGE="$setup_picture" \
    QS_DISABLE_FILE_WATCHER=1 QS_NO_RELOAD_POPUP=1 QS_DISABLE_CRASH_HANDLER=1 \
    systemd-cat -t omarchy-startup-cover -- quickshell -n -p "$OMARCHY_PATH/shell/startup-cover.qml" &
fi
' '' 1
replace bin/omarchy-system 'cover_ms=$(omarchy-shell shell showShutdownCover 2>/dev/null || true)' 'cover_ms=""' 1
