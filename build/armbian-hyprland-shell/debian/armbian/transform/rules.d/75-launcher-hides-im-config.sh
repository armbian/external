# Debian fcitx5 depends on im-config. Its launcher entry opens nothing in
# Hyprland, and Omarchy sets up the input method itself. Hide it as upstream
# hides other system entries. Match "footclient" too: the line
# com.nousresearch.hermes also ends in "hermes".
. "$TRANSFORM_LIB"

replace default/omarchy/launcher.hides 'footclient
hermes
' 'footclient
hermes
im-config
' 1
