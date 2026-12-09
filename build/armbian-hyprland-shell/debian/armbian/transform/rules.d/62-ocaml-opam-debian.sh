# OCaml: the opam web installer asks where to install and needs a terminal.
# Debian packages opam. opam init uses bubblewrap for its build sandbox:
# install both with apt. Remove drops the opam package, not the
# /usr/local/bin/opam of the web installer. bubblewrap stays: flatpak
# needs it.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-dev-env '  bash -c "$(curl -fsSL https://raw.githubusercontent.com/ocaml/opam/master/shell/install.sh)"
' '  omarchy-pkg-add opam bubblewrap
' 1

replace bin/omarchy-remove-dev-env '  if ! sudo rm -f /usr/local/bin/opam; then
    echo "Failed to remove the system opam launcher." >&2
    exit 1
  fi
' '  omarchy-pkg-drop opam
' 1
