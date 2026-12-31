// The plugin's kinds. The creature (`badlogic.pixi.creature`): a thing in a session, seen on the desktop of the machine that
// session works on, through whom people there talk to its agent. And the tools (`badlogic.pixi.tools`): whether agents may
// speak and act through him, one switch each. Data only: every facet imports it.

import { bool, editor, type IdOf, method, nul, obj, oneOf, type Static, str, viewer } from "@earendil-works/pi-roam/v1";
import { toolSwitches } from "@earendil-works/pi-roam/v1/harness";
import { Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { pixiPlugin } from "./plugin.ts";

/**
 * Where he is: `away` (switched off), `coming`, `here` (on `machine`'s desktop), or `stuck` (`why`: what is in the way; he
 * tries again by himself, or once the session works somewhere else).
 */
export const Whereabouts = obj({ kind: oneOf("away", "coming", "here", "stuck"), machine: str(), why: str() });

/** Where he is (see `Whereabouts`). */
export type Whereabouts = Static<typeof Whereabouts>;

/** The creature: whether he is out, where he is, and how he looks. Made in a session only. */
export const CreatureKind = pixiPlugin.thing("creature", {
	version: 1,
	make: { atLeast: editor },
	state: { out: bool(), where: Whereabouts, wears: Wears },
	methods: {
		/** Lets him out onto the desktop, or takes him in. */
		setOut: method(obj({ out: bool() }), nul()),
		/** Puts a look on him. */
		wear: method(Wears, nul()),
	},
	ticks: {
		read: { label: messages.message("tickRead"), gives: ["out", "where", "wears"], atLeast: viewer },
		edit: { label: messages.message("tickEdit"), gives: ["read", "setOut", "wear"], atLeast: editor },
	},
	input: obj({}),
});

/** A creature's id. */
export type CreatureId = IdOf<typeof CreatureKind>;
export const CreatureId = str<CreatureId>();

/** His one view. */
export const CreatureView = pixiPlugin.view("creature");

/** Every creature of the Pi: whom the server keeps on the desktops. */
export const Creatures = pixiPlugin.selection("creatures", {
	kinds: [CreatureKind],
	depth: "everything",
	sort: [{ by: "name", dir: "asc" }],
});

/** The tools' switches, in the order Settings shows them. */
export const PIXI_SWITCHES = ["come", "leave", "look", "say", "ask", "go", "mood"] as const;

/** The tools: one switch per tool; Use gives the agents those switched on. */
export const PixiToolsKind = pixiPlugin.thing("tools", toolSwitches(PIXI_SWITCHES, `${NAME}'s tools`));
