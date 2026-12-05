# Region switch (global, cn): Armbian keeps its apt mirrors, which
# armbian-config sets. The switch changes the region's settings and
# launchers only, then runs the update.
. "$TRANSFORM_LIB"

replace bin/omarchy-region-set 'omarchy-refresh-pacman
' '' 1
