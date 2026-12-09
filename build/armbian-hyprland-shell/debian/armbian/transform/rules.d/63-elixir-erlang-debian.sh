# Elixir and Phoenix: mise builds Erlang from source with kerl. Arch has
# the headers it needs in its base system, Debian does not: install them
# first. mise's Elixir needs this Erlang: the Debian erlang package is
# older and crashes it.
. "$TRANSFORM_LIB"

replace bin/omarchy-install-dev-env '  mise use --global erlang@latest
' '  omarchy-pkg-add build-essential autoconf m4 libncurses-dev libssl-dev
  mise use --global erlang@latest
' 2
