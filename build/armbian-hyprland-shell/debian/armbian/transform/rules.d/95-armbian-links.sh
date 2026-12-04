# Documentation, release notes and community point to Armbian.
. "$TRANSFORM_LIB"

# Learn > Armbian opens the Armbian documentation in every language.
replace bin/omarchy-launch-manual 'exec omarchy-launch-webapp "${site:-https://omarchy.org/}manual/"' 'exec omarchy-launch-webapp "https://docs.armbian.com/"' 1
replace bin/omarchy-update-confirm '"https://github.com/omacom/omarchy/releases/latest"' '"https://docs.armbian.com/releases/"' 1
replace bin/omarchy-update 'update.failedHelp https://omarchy.org/discord' 'update.failedHelp https://discord.armbian.com' 1
# discord.armbian.com redirects here. The launcher takes the invite code
# from the end of the URL for the Discord app.
replace bin/omarchy-launch-discord-community 'invite="https://discord.gg/tXFUdasqhY"' 'invite="https://discord.com/invite/armbian"' 1
