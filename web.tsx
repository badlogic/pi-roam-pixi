// The plugin on the page: his view, New Pixi session, his tools' switches, and the
// texts.

import { defineFacet, Pi, Translations } from "@earendil-works/pi-roam/v1";
import { Project } from "@earendil-works/pi-roam/v1/coding";
import { SessionWorkspace } from "@earendil-works/pi-roam/v1/sessions";
import { CheckRow, command, pageHold, Recommended, SmartToyIcon, thingPage } from "@earendil-works/pi-roam/v1/web";
import { CodingRailActions } from "@earendil-works/pi-roam/v1/web/coding";
import { switchesPage } from "@earendil-works/pi-roam/v1/web/harness";
import { CreatureKind, CreatureView, PIXI_SWITCHES, PixiToolsKind } from "./contract.ts";
import { messages } from "./messages.ts";
import { NewSession, NewSessionHold, PixiMake, SessionAsks } from "./new-session.tsx";
import { PixiView, READS } from "./pixi-view.tsx";
import { pixiPlugin } from "./plugin.ts";
import { PixiSettings, SETTINGS_READS } from "./settings.tsx";

export default defineFacet((_host, self) => {
	thingPage(self, CreatureKind, {
		title: messages.message("kindTitle"),
		icon: SmartToyIcon,
		views: [
			{
				id: CreatureView,
				title: messages.message("view"),
				area: "main",
				component: PixiView,
				read: READS,
			},
		],
		make: { component: PixiMake },
		settings: { component: PixiSettings, read: SETTINGS_READS },
	});
	// In New's ⋯ and first in its sheet: beside a session, as that is what it makes.
	self.contribute(Recommended, [
		{ place: Pi, kinds: [SessionWorkspace, CreatureKind] },
		{ place: Project, kinds: [SessionWorkspace, CreatureKind] },
	]);
	const asks = new SessionAsks();
	command(self, NewSession);
	pageHold(self, function NewPixiSession() {
		return <NewSessionHold asks={asks} />;
	});
	self.contribute(CodingRailActions, [
		{
			id: pixiPlugin.id("new-session"),
			title: messages.message("newSession"),
			order: 21,
			icon: SmartToyIcon,
			appliesTo: (row) =>
				row.kind === "workspace" && row.workspaceKind !== SessionWorkspace.name && row.presence.kind === "present",
			// The menu closes once this answered, and with it every sheet above its own: ours opens after that.
			run: async (row) => {
				setTimeout(() => asks.ask(row.workspace));
			},
		},
	]);
	switchesPage(self, PixiToolsKind, {
		makeRow: CheckRow,
		title: messages.message("toolsTitle"),
		icon: SmartToyIcon,
		switches: PIXI_SWITCHES,
		note: messages.message("toolsNote"),
		hiddenLine: messages.message("toolsHidden"),
		labels: {
			come: { label: messages.message("toolCome") },
			leave: { label: messages.message("toolLeave") },
			see: { label: messages.message("toolSee") },
			say: { label: messages.message("toolSay") },
			ask: { label: messages.message("toolAsk") },
			go: { label: messages.message("toolGo") },
			mood: { label: messages.message("toolMood") },
			"look-read": { label: messages.message("toolLookRead") },
			"look-change": { label: messages.message("toolLookChange") },
			"look-picture": { label: messages.message("toolLookPicture") },
			"look-save": { label: messages.message("toolLookSave") },
			"look-back": { label: messages.message("toolLookBack") },
			"look-forget": { label: messages.message("toolLookForget") },
			"set-up": { label: messages.message("toolSetUp") },
			"personality-read": { label: messages.message("toolPersonalityRead") },
			"personality-write": { label: messages.message("toolPersonalityWrite") },
			"new-session": { label: messages.message("toolMake") },
		},
	});
	self.contribute(Translations, messages.translations);
});
