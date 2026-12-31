// What the plugin's own facets share: the object the agents' tools call, and on the server a creature's kept state.

import { method, nul, obj, Server, SessionId, str, union } from "@earendil-works/pi-roam/v1";
import { CreatureId, Whereabouts } from "./contract.ts";
import { Wears } from "./looks.ts";
import { pixiPlugin } from "./plugin.ts";
import { Command } from "./protocol.ts";

/**
 * The creature of a session, for its agents alone: `creature` answers his thing, `null` where there is none; `run` asks
 * something of him and answers what he said, as JSON. For a session's own worker while a tools thing gives its agents Use.
 */
export const AgentsCreature = pixiPlugin.remote("agents", {
	version: 1,
	params: { session: SessionId },
	hostAddress: () => Server(),
	admission: obj({}),
	state: {},
	methods: {
		creature: method(obj({}), union([CreatureId, nul()])),
		run: method(obj({ command: Command }), obj({ answer: str() })),
	},
});

/** A creature's state on the server, for the keeper that writes where he is (`keeper.ts`) and the kind that shows it. */
export const CreatureState = pixiPlugin.local("keeping", {
	version: 1,
	params: { creature: CreatureId },
	members: {
		/** What a new one begins with. */
		start: method(obj({ owner: str(), wears: Wears }), nul()),
		/** Whose he is. */
		owner: method(obj({}), str()),
		setWhere: method(obj({ where: Whereabouts }), nul()),
	},
});
