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
