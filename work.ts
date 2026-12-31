// What he shows of the session's work: whether it works, and as far as a tool's name says it, what it does.

import type { Static } from "@earendil-works/pi-roam/v1";
import type { RunState } from "@earendil-works/pi-roam/v1/sessions";

/** What he has a sign for (`docs/protocol.md`, "busy"). */
export type Work = "think" | "read" | "write" | "run" | "wait";

/** The words of a tool's name that say what it does, the first that fits. */
const SIGNS: readonly (readonly [Work, RegExp])[] = [
	["wait", /(^|_)(ask|request|question|approve|approval)/],
	["write", /(^|_)(write|edit|patch)/],
	["read", /(^|_)(read|search|grep|find|ls|list|view|look|see|fetch)/],
];

/** What `run` shows; `undefined` while nothing runs. */
export function workOf(run: Static<typeof RunState> | undefined): Work | undefined {
	if (run?.kind !== "busy") return undefined;
	const step = run.work?.step;
	if (step?.kind !== "tools") return "think";
	const names = step.names.map((name) => name.toLowerCase());
	// Somebody's yes is what everything waits for; else the first tool that says something of itself.
	const signs = names.map((name) => SIGNS.find(([, word]) => word.test(name))?.[0] ?? "run");
	return signs.includes("wait") ? "wait" : (signs[0] ?? "run");
}
