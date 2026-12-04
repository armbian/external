# The login screen shows the session name. The greeter theme is in the
# overlay (usr/share/sddm/themes/omarchy).
. "$TRANSFORM_LIB"

replace default/wayland-sessions/omarchy.desktop 'Name=Omarchy (Hyprland uwsm)' 'Name=Armbian (Hyprland uwsm)' 1
replace default/wayland-sessions/omarchy.desktop 'Comment=Omarchy Hyprland' 'Comment=Armbian Hyprland' 1
