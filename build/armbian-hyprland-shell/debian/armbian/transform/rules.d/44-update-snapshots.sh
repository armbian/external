# Update: the snapper apt hook (80snapper) takes a snapshot of root before
# and after the package changes. omarchy-update takes no third one when the
# hook is on (DISABLE_APT_SNAPSHOT not yes) and root is the only config.
# Other configs, such as home, keep the explicit snapshot.
# Snapper without a config: armbian-snapshots.service sets it up, where the
# package is installed.
. "$TRANSFORM_LIB"

replace bin/omarchy-update '  omarchy-snapshot create || (($? == 127)) ||' '  { [[ -e /etc/apt/apt.conf.d/80snapper && $(ls /etc/snapper/configs 2>/dev/null) == root ]] &&
    [[ $(. /etc/default/snapper 2>/dev/null; echo "${DISABLE_APT_SNAPSHOT:-no}") != yes ]]; } ||
    omarchy-snapshot create || (($? == 127)) ||' 1

replace bin/omarchy-snapshot '    echo "$(omarchy-i18n snapshot.configure "sudo bash -euo pipefail \"$OMARCHY_PATH/install/config/snapper.sh\"")" >&2' '    if [[ -x /usr/lib/armbian-snapshots/setup ]]; then
      echo "$(omarchy-i18n snapshot.configure "sudo systemctl start armbian-snapshots.service")" >&2
    else
      echo "$(omarchy-i18n snapshot.configure "sudo bash -euo pipefail \"$OMARCHY_PATH/install/config/snapper.sh\"")" >&2
    fi' 1
