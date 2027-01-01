// What he shows of the session's work: whether it works, and as far as a tool's name says it, what it does.

import type { Static } from "@earendil-works/pi-roam/v1";
import type { RunState, SubagentRow } from "@earendil-works/pi-roam/v1/sessions";

/** What he has a sign for (`docs/protocol.md`, "busy"). */
export type Work = "think" | "read" | "write" | "run" | "wait";

/** The words of a tool's name that say what it does, the first that fits. */
const SIGNS: readonly (readonly [Work, RegExp])[] = [
	["wait", /(^|_)(ask|request|question|approve|approval)/],
	["write", /(^|_)(write|edit|patch)/],
	["read", /(^|_)(read|search|grep|find|ls|list|view|look|see|fetch)/],
];

/** Something he does on the side: a subagent of the session at work. To people it is he who does it. */
export type Aside = { readonly id: string; readonly name: string; readonly work: Work; readonly since: number };

/** What he does on the side now, of the session's `subagents`. */
export function asidesOf(subagents: readonly SubagentRow[]): Aside[] {
	return subagents.flatMap(({ conversation, name, run }) => {
		const work = workOf(run);
		const since = run.kind === "busy" ? run.work?.startedAt : undefined;
		return work === undefined ? [] : [{ id: conversation, name, work, since: Number(since ?? Date.now()) }];
	});
}

/** How one that is no longer at work ended; `undefined`: somebody stopped it, or it is gone. */
export function endOf(id: string, subagents: readonly SubagentRow[]): "done" | "failed" | undefined {
	const kind = subagents.find(({ conversation }) => conversation === id)?.run.kind;
	return kind === "idle" ? "done" : kind === "failed" ? "failed" : undefined;
}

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
