# Debian packages that Armbian installs add launcher entries for terminal
# tools: ImageMagick display, Midnight Commander and its editor. Arch
# packages have none. Hide them as upstream hides other tool entries.
# ImageMagick names its entry after its version: match the prefix
# (patch launcher-hides-prefix).
. "$TRANSFORM_LIB"

replace default/omarchy/launcher.hides 'cups
' 'cups
display-im*
' 1
replace default/omarchy/launcher.hides 'lstopo
' 'lstopo
mc
mcedit
' 1
