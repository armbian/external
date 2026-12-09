# OCaml: the opam web installer asks where to install and needs a terminal.
# Debian packages opam. opam init uses bubblewrap for its build sandbox:
# install both with apt.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-dev-env '  bash -c "$(curl -fsSL https://raw.githubusercontent.com/ocaml/opam/master/shell/install.sh)"
' '  omarchy-pkg-add opam bubblewrap
' 1
