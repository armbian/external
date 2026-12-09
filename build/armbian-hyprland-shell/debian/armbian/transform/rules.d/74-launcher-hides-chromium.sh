# The launcher has Browser: it opens the default browser, Chromium on
# Armbian. Hide the second Chromium entry. It stays the default browser.
. "$TRANSFORM_LIB"

replace default/omarchy/launcher.hides 'bvnc
' 'bvnc
chromium
' 1
