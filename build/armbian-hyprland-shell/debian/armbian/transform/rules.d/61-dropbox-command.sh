# Dropbox: the Arch dropbox-cli command is /usr/bin/dropbox in the Debian
# nautilus-dropbox package. The package name dropbox-cli stays: deps.map
# maps it.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-service-dropbox 'uwsm-app -- dropbox-cli start' 'uwsm-app -- dropbox start' 1
replace bin/omarchy-remove-service-dropbox 'dropbox-cli stop' 'dropbox stop' 1
replace bin/omarchy-runs-dropbox 'omarchy-cmd-present dropbox-cli && dropbox-cli running' 'omarchy-cmd-present dropbox && dropbox running' 1
replace shell/plugins/panels/dropbox/Service.qml '["dropbox-cli", ' '["dropbox", ' 3
replace shell/plugins/panels/dropbox/status.py 'shutil.which("dropbox-cli")' 'shutil.which("dropbox")' 1
