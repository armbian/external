# The agents panel offers sign-in to Grok, Gemini (Antigravity), Muse, Cursor
# and Copilot, and in China to Kimi. Armbian ships Claude Code, Codex and
# OpenCode. Leave the others out of the add picker, as upstream does for Kimi.
# An existing sign-in still works. adapt.list: done.
. "$TRANSFORM_LIB"

f=shell/plugins/agents/Panel.qml
replace "$f" '{ providerId: "grok", providerName: "Grok", group: "subscription" },' \
	'{ providerId: "grok", providerName: "Grok", group: "" },' 1
replace "$f" '{ providerId: "agy", providerName: "Gemini", group: "subscription" },' \
	'{ providerId: "agy", providerName: "Gemini", group: "" },' 1
replace "$f" '{ providerId: "muse", providerName: "Muse", group: "subscription", printsPage: true },' \
	'{ providerId: "muse", providerName: "Muse", group: "", printsPage: true },' 1
replace "$f" '{ providerId: "cursor", providerName: "Cursor", group: "subscription" },' \
	'{ providerId: "cursor", providerName: "Cursor", group: "" },' 1
replace "$f" '{ providerId: "copilot", providerName: "Copilot", group: "subscription", limitsElsewhere: true },' \
	'{ providerId: "copilot", providerName: "Copilot", group: "", limitsElsewhere: true },' 1
replace "$f" 'subscription: ["minimax", "zai", "kimi"],' 'subscription: ["minimax", "zai"],' 1
