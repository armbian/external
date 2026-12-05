# Scripts outside the omarchy-pkg-* helpers that call pacman directly.
. "$TRANSFORM_LIB"

# Fingerprint setup installs its packages on demand: the terminal setup and
# the panel's enroll helper (root, through pkexec). Debian splits the PAM
# module into libpam-fprintd. deps.map names libfprint-git libfprint-2-2.
# A reader on a vendor TOD library (Debian libfprint-2-tod1) keeps it.
for f in bin/omarchy-setup-security-fingerprint bin/omarchy-setup-security-fingerprint-enroll; do
	replace "$f" 'fprintd usbutils)' 'fprintd libpam-fprintd usbutils)' 2
	replace "$f" 'libfprint_owner=$(pacman -Qqo /usr/lib/libfprint-2.so.2 2>/dev/null || true)' 'libfprint_owner=$(dpkg-query -S "/usr/lib/*/libfprint-2.so.2" 2>/dev/null | head -1 | cut -d: -f1)' 1
	replace "$f" '$libfprint_owner != "libfprint" &&' '$libfprint_owner != "libfprint-2-2" &&' 1
done
replace bin/omarchy-setup-security-fingerprint 'sudo pacman -S --needed --noconfirm --ask 4 -- "${packages[@]}"' 'omarchy-pkg-add "${packages[@]}"' 1
replace bin/omarchy-setup-security-fingerprint-enroll 'pacman -S --needed --noconfirm --ask 4 -- "${packages[@]}" </dev/null >&2' 'omarchy-pkg-add "${packages[@]}" </dev/null >&2' 1

# Remove a launcher entry: find and remove the owning package with dpkg/apt.
replace bin/omarchy-remove-launcher-entry 'pacman -Qqo -- "$desktop_file" 2>/dev/null | head -1' 'dpkg-query -S -- "$desktop_file" 2>/dev/null | head -1 | cut -d: -f1 | cut -d, -f1' 1
replace bin/omarchy-remove-launcher-entry 'sudo pacman -Rns $quoted_package' 'omarchy-pkg-drop $quoted_package' 1

# Log upload: package list from dpkg, upload to the Armbian paste service.
replace bin/omarchy-upload-log 'INSTALLED PACKAGES (pacman -Q)' 'INSTALLED PACKAGES (dpkg-query -W)' 1
replace bin/omarchy-upload-log 'pacman -Q 2>/dev/null' 'dpkg-query -W 2>/dev/null' 1
replace bin/omarchy-upload-log 'curl -sf -F "file=@$TEMP_LOG" -Fexpires=24 https://logs.omarchy.org/' 'curl -sf --data-binary "@$TEMP_LOG" https://paste.armbian.com/log' 1
replace bin/omarchy-upload-log 'logs.omarchy.org' 'paste.armbian.com' 5

# Curated apps (agents, AI apps, CLI tools) install without a password at the
# machine through pkexec and the upstream polkit policy, which names their
# Arch names. Root installs the Debian names. Other packages go through
# omarchy-pkg-add as root.
replace bin/omarchy-pkg-add-curated '  exec /usr/bin/pacman -S --noconfirm --needed -- "$1"' '  names=$(/usr/bin/omarchy-pkg-debname "$1") || exit 1
  DEBIAN_FRONTEND=noninteractive exec /usr/bin/apt-get install -y -- $names' 1
replace bin/omarchy-pkg-add-curated '    pkexec /usr/bin/pacman -S --noconfirm --needed -- "${others[@]}" && omarchy-pkg-present "${others[@]}"' '    pkexec /usr/bin/omarchy-pkg-add "${others[@]}"' 1

# Local models: the agents panel installs podman and crun through polkit.
replace bin/omarchy-models '      pkexec /usr/bin/pacman -S --noconfirm --needed -- "${packages[@]}"' '      pkexec /usr/bin/omarchy-pkg-add "${packages[@]}"' 1

# App versions in the app grid: the owning package and its version from dpkg.
old=$(cat <<'EOF_OLD'
LC_ALL=C pacman -Qo "${files[@]}" 2>/dev/null | while IFS= read -r line; do
  [[ $line =~ ^(.*)\ is\ owned\ by\ [^\ ]+\ ([^\ ]+)$ ]] || continue
  file="${BASH_REMATCH[1]}"
  version="${BASH_REMATCH[2]#*:}"
EOF_OLD
)
new=$(cat <<'EOF_NEW'
LC_ALL=C dpkg-query -S "${files[@]}" 2>/dev/null | while IFS= read -r line; do
  [[ $line =~ ^(.+):\ (/.*)$ ]] || continue
  file="${BASH_REMATCH[2]}"
  version=$(dpkg-query -W -f='${Version}' "${BASH_REMATCH[1]%%,*}" 2>/dev/null) || continue
  version="${version#*:}"
EOF_NEW
)
replace bin/omarchy-launch-versions "$old" "$new" 1
