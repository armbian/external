# Lutris: upstream points the Arch /usr/bin/lutris at the system Python,
# past a mise Python. Debian installs /usr/games/lutris, which already
# starts /usr/bin/python3: no change needed.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-gaming-lutris "sudo sed -i '/env python3/ c\\#!/bin/python3' /usr/bin/lutris
" '' 1
