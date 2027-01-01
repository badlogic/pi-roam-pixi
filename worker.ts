// The plugin on a session's worker: the tools through the tools thing in effect, each while its switch is on.

import { contribute, defineFacet } from "@earendil-works/pi-roam/v1";
import { WorkerRuntime } from "@earendil-works/pi-roam/v1/worker";
import { switchedTools, switchesTools, thingHarness } from "@earendil-works/pi-roam/v1/worker/harness";
import { aloudSection, characterSection } from "./character.ts";
import { CreatureKind, PIXI_SWITCHES, PixiToolsKind } from "./contract.ts";
import { serveEyes } from "./eyes.ts";
import { NAME } from "./name.ts";
import { pixiPlugin } from "./plugin.ts";
import { PIXI_DESCRIPTION, PIXI_INSTRUCTIONS, pixiTools } from "./tools.ts";

export default defineFacet((host, facet) => {
	switchesTools(facet, PixiToolsKind, {
		description: PIXI_DESCRIPTION,
		instructions: PIXI_INSTRUCTIONS,
		names: PIXI_SWITCHES,
		seed: `${NAME}'s tools`,
		scope: "main",
	});
	serveEyes(host);
	thingHarness(facet, CreatureKind, (things) => ({ prompt: [characterSection(things), aloudSection(things)] }));
	// A registry is read from an object's `self`, so the tools come from a host-lifetime object of their own.
	contribute(host, pixiPlugin.id("agent"), (part) => {
		const { session } = part.registry(WorkerRuntime).value;
		switchedTools(part, PixiToolsKind, pixiTools(session));
	});
});
