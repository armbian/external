# Update: the snapper apt hook (80snapper) of armbian-snapshots takes a
# snapshot before and after the package changes. omarchy-update takes no
# third one then.
# Snapper without a config: armbian-snapshots.service sets it up, where the
# package is installed.
. "$TRANSFORM_LIB"

replace bin/omarchy-update '  omarchy-snapshot create || (($? == 127)) ||' '  [[ -e /etc/apt/apt.conf.d/80snapper && -e /etc/snapper/configs/root ]] ||
    omarchy-snapshot create || (($? == 127)) ||' 1

replace bin/omarchy-snapshot '    echo "$(omarchy-i18n snapshot.configure "sudo bash -euo pipefail \"$OMARCHY_PATH/install/config/snapper.sh\"")" >&2' '    if [[ -x /usr/lib/armbian-snapshots/setup ]]; then
      echo "$(omarchy-i18n snapshot.configure "sudo systemctl start armbian-snapshots.service")" >&2
    else
      echo "$(omarchy-i18n snapshot.configure "sudo bash -euo pipefail \"$OMARCHY_PATH/install/config/snapper.sh\"")" >&2
    fi' 1
