// The plugin end to end: a real Pi Roam server, a session worker with a scripted model, and the real program of his body,
// without a desktop. One server per case.

import assert from "node:assert/strict";
import { afterEach, beforeEach, it } from "node:test";
import { hand, isPixis, script, shown, TOOLS, World } from "./world.ts";

let world: World;
beforeEach(async () => {
	world = await World.open();
});
afterEach(async () => {
	assert.deepEqual(await world.close(), []);
});

const COME = script(`await ${TOOLS}come({}); return "ok"`);

it("comes out when the agent lets him, and what a person writes to him is answered in his bubble", async () => {
	const session = await world.session([COME, "He is out.", "**Fine.** Line 13 is `wrong`."]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await shown(({ at }) => at !== null, "he is seen");
	await hand({ typed: "what is wrong?" });
	const entries = await world.entries(
		session,
		(all) => all.some(isPixis) && all.at(-1)?.kind === "pi.assistant",
		"the answer",
	);
	assert.match(JSON.stringify(entries.find(isPixis)!.model), /wrote to you through Pixi:.*what is wrong\?/);
	const { bubble } = await shown((now) => now.bubble !== null, "the answer in his bubble");
	assert.deepEqual(bubble, { text: "Fine. Line 13 is wrong.", hint: "Write to Pixi…", buttons: [] });
});

it("looks, goes to a window, asks, and the answer reaches the agent", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(
			`const { windows } = await ${TOOLS}look({}); const { on } = await ${TOOLS}go({ window: "notes" }); ` +
				`await ${TOOLS}mood({ mood: "happy" }); await ${TOOLS}ask({ text: "Tea?", buttons: ["Yes", "No"] }); ` +
				"return { windows: windows.length, on: on.app };",
		),
		"Asked.",
		"Then no tea.",
	]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await world.say(session, "Ask whether they want tea");
	await shown(({ bubble }) => bubble?.text === "Tea?", "the question");
	const asked = await world.entries(
		session,
		(all) => JSON.stringify(all.at(-1)?.model).includes("Asked."),
		"the turn's end",
	);
	assert.match(JSON.stringify(asked), /\\"windows\\":2,\\"on\\":\\"Notes\\"/);
	await hand({ chosen: 1 });
	const entries = await world.entries(
		session,
		(all) => JSON.stringify(all.at(-1)?.model).includes("no tea"),
		"the answer's turn",
	);
	assert.match(JSON.stringify(entries.findLast(isPixis)!.model), /Tea\?.*The answer: No/);
	await shown(({ bubble }) => bubble?.text === "Then no tea.", "its answer in his bubble");
});

it("tells of a window he was set down on, and a click alone wakes nobody", async () => {
	const session = await world.session([COME, "Out.", "A shopping list. No beer on it?"]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	const { at } = await shown((now) => now.at !== null, "he is seen");
	await new Promise((resolve) => setTimeout(resolve, 1500));
	const now = (await shown((it) => it.at !== null, "he is seen")).at ?? at!;
	// `Life::middle` on his canvas.
	const middle = [now[0] + 104, now[1] + 114];
	await hand({ press: middle }, { release: true });
	await shown(({ bubble }) => bubble?.hint === "Write to Pixi…", "a click opens the field");
	await hand({ closed: true });
	const target = [360, 560];
	const way = Array.from({ length: 40 }, (_, i) => ({
		drag: [
			middle[0]! + ((target[0]! - middle[0]!) * (i + 1)) / 40,
			middle[1]! + ((target[1]! - middle[1]!) * (i + 1)) / 40,
		],
	}));
	await hand({ press: middle }, ...way);
	await new Promise((resolve) => setTimeout(resolve, 300));
	await hand({ drag: target }, { drag: target });
	await new Promise((resolve) => setTimeout(resolve, 200));
	await hand({ drag: target }, { release: true });
	const entries = await world.entries(
		session,
		(all) => JSON.stringify(all.at(-1)?.model).includes("No beer"),
		"the remark",
	);
	const told = entries.filter(isPixis);
	assert.equal(told.length, 1, "the click told nobody");
	assert.match(JSON.stringify(told[0]!.model), /set Pixi down on a window.*Notes, titled/);
	await shown(({ bubble }) => bubble?.text.startsWith("A shopping list") === true, "the remark in his bubble");
});

it("goes in and comes out again by his switch, and says why he can't act while in", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(`return await ${TOOLS}say({ text: "Hello?" })`),
		"He is in.",
	]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await world.setOut(session, false);
	await world.where(session, ({ kind }) => kind === "away", "he is in");
	await assert.rejects(
		shown(() => true, "nobody"),
		/ENOENT|ECONNREFUSED|undefined/,
	);
	await world.say(session, "Say hello");
	const entries = await world.entries(
		session,
		(all) => JSON.stringify(all.at(-1)?.model).includes("He is in."),
		"the turn's end",
	);
	assert.match(JSON.stringify(entries), /not on a desktop now/);
	await world.setOut(session, true);
	await world.where(session, ({ kind }) => kind === "here", "he is out again");
	await shown(({ at }) => at !== null, "he is seen again");
});

it("changes his look at once, keeps what he has on where another is wrong, and wears it when he comes again", async () => {
	const session = await world.session([COME, "Out."]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await shown(({ wears }) => wears === "Buddy", "he comes as Buddy");
	await world.edit(session, (edit, ctx) => edit.wear({ look: "monday", changes: {} }, ctx));
	await shown(({ wears }) => wears === "Monday", "Monday");
	await assert.rejects(
		world.edit(session, (edit, ctx) => edit.wear({ look: "tuesday", changes: {} }, ctx)),
		/no look "tuesday"; there are buddy, peep, mochi, monday, noodle/,
	);
	const eyes = (pupil: number) => ({ look: "noodle", changes: { name: "Mine", eyes: { left: { pupil } } } });
	await world.edit(session, (edit, ctx) => edit.wear(eyes(7), ctx));
	await new Promise((resolve) => setTimeout(resolve, 500));
	await shown(({ at, wears }) => at !== null && wears === "Monday", "he keeps Monday on");
	await world.edit(session, (edit, ctx) => edit.wear(eyes(0.3), ctx));
	await shown(({ wears }) => wears === "Mine", "his own");
	await world.setOut(session, false);
	await world.where(session, ({ kind }) => kind === "away", "he is in");
	await world.setOut(session, true);
	await world.where(session, ({ kind }) => kind === "here", "he is out again");
	await shown(({ wears }) => wears === "Mine", "still his own");
});
