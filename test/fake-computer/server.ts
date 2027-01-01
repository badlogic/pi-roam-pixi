// A stand-in for the Computer use plugin: its object for a session's agents, open to that session's worker alone, which answers what
// the test says (`globalThis.fakeComputer`, `look.test.ts`).

import {
	allow,
	arr,
	bool,
	bytes,
	constant,
	defineFacet,
	deny,
	int,
	invalid,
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
import { switchesValue, toolSwitches } from "@earendil-works/pi-roam/v1/harness";
import { serveToolSwitches } from "@earendil-works/pi-roam/v1/server/harness";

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

const AgentComputers = plugin("badlogic.mac-cu").remote("agent-computers", {
	version: 1,
	params: { session: SessionId },
	hostAddress: () => Server(),
	admission: obj({}),
	state: {},
	methods: {
		run: method(obj({ machine: MachineId, command: Command }), obj({ answer: str(), picture: opt(bytes()) })),
	},
});

const ToolsKind = plugin("badlogic.mac-cu").thing("tools", toolSwitches(["tree"], "Computer use tools"));
const Switches = plugin("badlogic.mac-cu").thingValue(ToolsKind, "switches", switchesValue(["tree"]));

const fake = () =>
	(globalThis as unknown as { fakeComputer: { asked: object[]; tree: object | undefined } }).fakeComputer;

export default defineFacet((host) => {
	serveToolSwitches(host, ToolsKind, ["tree"], Switches);
	host.serve(
		AgentComputers,
		() => ({
			run: async ({ command }) => {
				fake().asked.push(command);
				if (fake().tree === undefined) throw invalid("args", "Accessibility is not allowed on this computer");
				return { answer: JSON.stringify(fake().tree) };
			},
		}),
		{
			admit: ({ session }, principal) =>
				constant(
					principal.kind === "worker" && principal.session === session ? allow({}) : deny("its agents only"),
				),
		},
	);
});
