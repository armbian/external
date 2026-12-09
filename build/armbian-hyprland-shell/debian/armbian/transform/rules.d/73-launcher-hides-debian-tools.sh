# Debian packages that Armbian installs add launcher entries for terminal
# tools: ImageMagick display, Midnight Commander and its editor. Arch
# packages have none. Hide them as upstream hides other tool entries.
. "$TRANSFORM_LIB"

replace default/omarchy/launcher.hides 'cups
' 'cups
display-im7.q16
' 1
replace default/omarchy/launcher.hides 'lstopo
' 'lstopo
mc
mcedit
' 1
