// What runs in the background is what he does on the side: to people it is he who does it, and each can be stopped alone.

import assert from "node:assert/strict";
import { it } from "node:test";
import { asidesOf, endOf } from "../work.ts";
import { hand, script, shown, World } from "./world.ts";

it("shows a subagent's work as his own, free to be talked to, and stops it alone", async () => {
	const world = await World.open();
	try {
		// Each conversation gets these in turn: the subagent, which can't spawn one of its own, works for a minute.
		const session = await world.session([
			script(
				'try { await tools.pi__subagents__tools__spawn({ name: "Looking through your Downloads", task: "look" }); return "ok"; } ' +
					'catch { await tools.bash({ command: "sleep 60" }); }',
			),
			"I'm looking through your Downloads.",
			"It is noon.",
		]);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		await world.say(session, "How big are my Downloads?");
		await hand({ closed: true });
		await shown(
			({ asides }) => asides[0]?.startsWith("Looking through your Downloads") === true,
			"what he does on the side",
		);
		await shown(({ work, asides }) => work === null && asides.length === 1, "he himself is free");
		await hand({ stopAt: 0 });
		await shown(({ asides }) => asides.length === 0, "it goes");
		assert.deepEqual(await world.subagents(session), [["Looking through your Downloads", "stopped"]]);
	} finally {
		assert.deepEqual(await world.close(), []);
	}
});

it("tells how each ended", () => {
	const row = (conversation: string, run: object) => ({ conversation, name: `Doing ${conversation}`, run }) as never;
	const rows = [
		row("2", { kind: "busy", work: { startedAt: 1000, rounds: 1, step: { kind: "tools", names: ["read"] } } }),
		row("3", { kind: "idle" }),
		row("4", { kind: "failed", reason: "x" }),
		row("5", { kind: "stopped" }),
	];
	assert.deepEqual(asidesOf(rows), [{ id: "2", name: "Doing 2", work: "read", since: 1000 }]);
	assert.deepEqual(
		["3", "4", "5", "6"].map((id) => endOf(id, rows)),
		["done", "failed", undefined, undefined],
	);
});
