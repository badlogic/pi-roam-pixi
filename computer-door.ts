// The Computer use plugin's object for a session's agents (`badlogic.mac-cu`, `AgentComputers` in its `own.ts` and `Command` in its
// `protocol.ts`, 0.5.1; MIT, Copyright (c) 2026 Mario Zechner), as Pixi uses it: `tree` alone. Restated here instead of imported, as he
// works without that plugin, and word for word, as Pi Roam compares the whole shape: where that plugin serves another one he reads no
// windows, and says so.

import {
	arr,
	bool,
	bytes,
	int,
	method,
	num,
	obj,
	oneOf,
	opt,
	plugin,
	Server,
	SessionId,
	str,
} from "@earendil-works/pi-roam/v1";
import { MachineId } from "@earendil-works/pi-roam/v1/environments";

const TEXT_MAX = 100_000;
const SCROLL_MAX = 10_000;
const Place = num({ min: 0, max: 100_000 });
const Scroll = num({ min: -SCROLL_MAX, max: SCROLL_MAX });
const Command = obj({
	do: oneOf(
		"status",
		"permissions",
		"apps",
		"tree",
		"screenshot",
		"press",
		"type",
		"key",
		"click",
		"scroll",
		"close_menu",
	),
	app: opt(str({ min: 1, max: 300 })),
	window: opt(str({ min: 1, max: 300 })),
	ref: opt(str({ max: 20 })),
	label: opt(str({ max: 1000 })),
	role: opt(str({ max: 60 })),
	x: opt(Place),
	y: opt(Place),
	text: opt(str({ max: TEXT_MAX })),
	replace: opt(bool()),
	key: opt(str({ min: 1, max: 60 })),
	menu: opt(str({ min: 1, max: 300 })),
	choose: opt(str({ min: 1, max: 300 })),
	contextMenu: opt(bool()),
	button: opt(oneOf("left", "right")),
	count: opt(int({ min: 1, max: 100 })),
	dx: opt(Scroll),
	dy: opt(Scroll),
	limit: opt(int({ min: 1, max: 5000 })),
	offscreen: opt(bool()),
	see: opt(oneOf("changes", "screenshot")),
	size: opt(int({ min: 64, max: 4096 })),
	region: opt(arr(Place, { min: 4, max: 4 })),
	mayDisturb: opt(bool()),
});

/** The kind of that plugin's tools: whether a session's agents are given them says whether there is anything to ask. */
export const COMPUTER_TOOLS = "badlogic.mac-cu.tools";

/** Does one command on a machine the session's agents may work on, for the session's own worker alone. */
export const AgentComputers = plugin("badlogic.mac-cu").remote("agent-computers", {
	version: 1,
	params: { session: SessionId },
	hostAddress: () => Server(),
	admission: obj({}),
	state: {},
	methods: {
		run: method(obj({ machine: MachineId, command: Command }), obj({ answer: str(), picture: opt(bytes()) })),
	},
});
