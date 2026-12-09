# OCaml: the opam web installer asks where to install and needs a terminal.
# Debian packages opam. opam init uses bubblewrap for its build sandbox:
# install both with apt. Remove drops the opam package, not the
# /usr/local/bin/opam of the web installer, and stops when that fails:
# ~/.opam stays, so the Remove entry stays for a retry. bubblewrap stays:
# flatpak needs it.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-dev-env '  bash -c "$(curl -fsSL https://raw.githubusercontent.com/ocaml/opam/master/shell/install.sh)"
' '  omarchy-pkg-add opam bubblewrap
' 1

replace bin/omarchy-remove-dev-env '  opam switch remove default -y 2>/dev/null || true
  rm -rf ~/.opam 2>/dev/null || true
  if ! sudo rm -f /usr/local/bin/opam; then
    echo "Failed to remove the system opam launcher." >&2
    exit 1
  fi
' '  opam switch remove default -y 2>/dev/null || true
  if ! omarchy-pkg-drop opam; then
    echo "Failed to remove the opam package." >&2
    exit 1
  fi
  rm -rf ~/.opam 2>/dev/null || true
' 1
