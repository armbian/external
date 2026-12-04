# New users start with the Armbian theme (debian/armbian/overlay), not the
# region default (Tokyo Night, Jade Horse in cn). Other themes stay available
# in the theme menu. A theme made for the hardware still comes first.
. "$TRANSFORM_LIB"

replace default/regions/global/theme 'Tokyo Night' 'armbian' 1
replace default/regions/cn/theme 'Jade Horse' 'armbian' 1
