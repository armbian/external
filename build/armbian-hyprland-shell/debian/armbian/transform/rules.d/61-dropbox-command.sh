# Dropbox: the Arch dropbox-cli command is /usr/bin/dropbox in the Debian
# nautilus-dropbox package. The package name dropbox-cli stays: deps.map
# maps it. Debian does not ship the daemon: "start -i" downloads it on the
# first start, and does nothing more once it is there.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-service-dropbox 'uwsm-app -- dropbox-cli start' 'uwsm-app -- dropbox start -i' 1
replace bin/omarchy-remove-service-dropbox 'dropbox-cli stop' 'dropbox stop' 1
replace shell/plugins/panels/dropbox/Service.qml 'loginProcess.command = ["dropbox-cli", "start"]' 'loginProcess.command = ["dropbox", "start", "-i"]' 1
replace shell/plugins/panels/dropbox/Service.qml '["dropbox-cli", ' '["dropbox", ' 2
replace shell/plugins/panels/dropbox/status.py 'shutil.which("dropbox-cli")' 'shutil.which("dropbox")' 1

# "dropbox running" exits 0 when Dropbox is stopped (status.py says so).
# Use only the process check.
replace bin/omarchy-runs-dropbox 'if omarchy-cmd-present dropbox-cli && dropbox-cli running >/dev/null 2>&1; then
  exit 0
fi
' '' 1
