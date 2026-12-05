# Run only the upstream migrations in migrations.allow. Mark the others done
# without running them: they install Arch packages or change Arch boot and
# hardware setup. A migration that is not in the list is not pending either,
# so no update notice asks for it.
. "$TRANSFORM_LIB"

allow='/usr/share/armbian-hyprland-shell/migrations.allow'

replace bin/omarchy-migrate 'migration_entries() {' "allowed() {
  awk -v n=\"\$1\" '!/^#/ && \$1 == n { found = 1 } END { exit !found }' $allow 2>/dev/null
}

migration_entries() {" 1

# --pending: a migration that Armbian skips is not pending.
replace bin/omarchy-migrate '    if [[ ! -f $marker ]]; then
      printf' '    if [[ ! -f $marker ]] && allowed "$name"; then
      printf' 1

replace bin/omarchy-migrate '  if [[ ! -f $marker ]]; then
    echo -e' '  if [[ ! -f $marker ]] && ! allowed "$name"; then
    mkdir -p "$(dirname "$marker")"
    touch "$marker"
  elif [[ ! -f $marker ]]; then
    echo -e' 1
