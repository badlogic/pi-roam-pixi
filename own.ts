// What the plugin's own facets share: the object the agents' tools call, and on the server a creature's kept state.

import {
	arr,
	bool,
	method,
	nul,
	obj,
	oneOf,
	Server,
	SessionId,
	type Static,
	str,
	union,
	WorkspaceId,
} from "@earendil-works/pi-roam/v1";
import { MachineId } from "@earendil-works/pi-roam/v1/environments";
import { CreatureId, FolderOn, Whereabouts } from "./contract.ts";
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
		/** His session works in that folder now. */
		worksIn: method(FolderOn, nul()),
	},
});

/** The system of a machine as it matters here: one he has a body for (`linux`: the tests'), `none`, or nobody could look yet. */
export const FoundSystem = oneOf("macos", "windows", "linux", "none", "unknown");

/** The system of a machine (see `FoundSystem`). */
export type FoundSystem = Static<typeof FoundSystem>;

/** What a look at machines found: whether the usual one has a desktop, and each one's system and whether it answers now. */
export const Looked = obj({
	usual: oneOf("desktop", "none", "unknown"),
	systems: arr(obj({ machine: MachineId, system: FoundSystem, isOffline: bool() })),
});

/**
 * Which machines he could be seen on, for whoever makes a session in `workspace`: looked at once, by a harmless command there, and
 * remembered, so one that is off is known too. Only machines the caller may use are looked at.
 */
export const Desktops = pixiPlugin.remote("desktops", {
	version: 1,
	params: { workspace: WorkspaceId },
	hostAddress: () => Server(),
	admission: obj({}),
	state: {},
	methods: { look: method(obj({ machines: arr(MachineId, { max: 200 }) }), Looked) },
});

/** The systems found so far. Server code only. */
export const KnownSystems = pixiPlugin.local("known-systems", {
	version: 1,
	params: {},
	members: {
		of: method(obj({ machine: MachineId }), union([FoundSystem, nul()])),
		remember: method(obj({ machine: MachineId, system: FoundSystem }), nul()),
	},
});
