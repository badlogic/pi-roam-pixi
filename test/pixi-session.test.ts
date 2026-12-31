// The two steps of a session with a Pixi in it, and what is left when the second fails.

import assert from "node:assert/strict";
import { it } from "node:test";
import { madeTogether } from "../pixi-session.ts";

const failing = (remove: () => Promise<unknown>) =>
	madeTogether({
		session: async () => "session",
		pixi: async () => {
			throw new Error("he can't be made");
		},
		remove,
	});

it("answers both, and removes nothing", async () => {
	const remove = () => assert.fail("removed");
	const made = await madeTogether({ session: async () => 1, pixi: async (session) => session + 1, remove });
	assert.deepEqual(made, { session: 1, pixi: 2 });
});

it("takes the session away when he can't be made, and says why he couldn't", async () => {
	const removed: string[] = [];
	await assert.rejects(
		failing(async () => removed.push("session")),
		{ message: "he can't be made" },
	);
	assert.deepEqual(removed, ["session"]);
});

it("says that a session was left behind where it may not be removed", async () => {
	await assert.rejects(
		failing(async () => {
			throw new Error("no");
		}),
		/he can't be made \(An empty session was left behind/,
	);
});
