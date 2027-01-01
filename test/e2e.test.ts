// The plugin end to end: a real Pi Roam server, a session worker with a scripted model, and the real program of his body,
// without a desktop. One server per case.

import assert from "node:assert/strict";
import { afterEach, beforeEach, it } from "node:test";
import type { SessionId } from "@earendil-works/pi-roam/v1";
import { DEFAULT } from "../personality.ts";
import { answerOf, hand, isPixis, script, shown, TOOLS, World } from "./world.ts";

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
	const { bubble } = await shown((now) => now.bubble?.thinks === false, "the answer in his bubble");
	assert.deepEqual(bubble, {
		mine: "what is wrong?",
		text: "Fine. Line 13 is wrong.",
		thinks: false,
		hint: "Message Pixi…",
		draft: "",
		buttons: [],
		mode: "write",
	});
});

it("looks, goes to a window, asks, and the answer reaches the agent", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(
			`const { windows } = await ${TOOLS}see({}); const { on } = await ${TOOLS}go({ window: "notes" }); ` +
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
	await shown(({ bubble }) => bubble?.hint === "Message Pixi…", "a click opens the field");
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
	assert.match(
		JSON.stringify(told[0]!.model),
		/set Pixi down on a window.*Notes \(process 501\), titled.*was not read/,
	);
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
		/ENOENT|ECONNREFUSED|ECONNRESET|undefined/,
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
	await world.edit(session, (edit, ctx) => edit.change({ look: "Monday" }, ctx));
	await shown(({ wears }) => wears === "Monday", "Monday");
	await assert.rejects(
		world.edit(session, (edit, ctx) => edit.change({ look: "tuesday" }, ctx)),
		/no look "tuesday"; there are buddy, peep, mochi, monday, noodle,/,
	);
	const eyes = (pupil: number) => ({ look: "noodle", change: { name: "Mine", eyes: { left: { pupil } } } });
	await assert.rejects(
		world.edit(session, (edit, ctx) => edit.change(eyes(7), ctx)),
		/eyes\.left\.pupil is 7, it goes from 0\.05 to 0\.95/,
	);
	await shown(({ at, wears }) => at !== null && wears === "Monday", "he keeps Monday on");
	await world.edit(session, (edit, ctx) => edit.change(eyes(0.3), ctx));
	await shown(({ wears }) => wears === "Mine", "his own");
	await world.setOut(session, false);
	await world.where(session, ({ kind }) => kind === "away", "he is in");
	await world.setOut(session, true);
	await world.where(session, ({ kind }) => kind === "here", "he is out again");
	await shown(({ wears }) => wears === "Mine", "still his own");
});

it("has his look changed by the agent, who sees a picture, keeps one under a name and goes back", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(
			`const { guide, ready } = await ${TOOLS}look_read({ guide: true }); ` +
				`const wrong = await ${TOOLS}look_change({ change: { solids: { hat: { colour: "hatred" } } } }).catch((e) => e.message); ` +
				`const seen = await ${TOOLS}look_change({ look: "peep", change: { solids: { hat: { at: [210, -40, 0], size: [60, 40, 60], colour: "ink" } } }, poses: ["calm", "happy"] }); ` +
				`await ${TOOLS}look_save({ name: "Hat" }); await ${TOOLS}look_back({}); const before = await ${TOOLS}look_read({}); ` +
				`await ${TOOLS}look_change({ look: "hat" }); const { wears, saved } = await ${TOOLS}look_read({}); image(seen.image); ` +
				"return { guide: guide.slice(0, 7), ready: ready.length, wrong, picture: seen.image.data.slice(0, 11), before: before.wears.look, look: wears.look, name: wears.changes.name, saved };",
		),
		"He has a hat.",
	]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await world.say(session, "Give him a hat");
	await shown(({ wears }) => wears === "Hat", "the hat");
	const entries = await world.entries(
		session,
		(all) => JSON.stringify(all.at(-1)?.model).includes("He has a hat."),
		"the turn's end",
	);
	assert.deepEqual(answerOf(entries), {
		guide: "# Looks",
		ready: 11,
		wrong: 'solids.hat.colour: there is no colour "hatred"; name one of colours (blue, cheek, coffee, hair, ink, lid, red, white, yellow) or write one as "#d9a93a"',
		picture: "iVBORw0KGgo",
		before: "buddy",
		look: "peep",
		name: "Hat",
		saved: ["Hat"],
	});
});

it("makes a session with a Pixi of its own, and none where the look is wrong", async () => {
	const session = await world.session([
		script(
			`const workspace = ${JSON.stringify(world.pi)}; ` +
				`const wrong = await ${TOOLS}new_session({ workspace, name: "Nobody", look: "nobody" }).catch((e) => e.message); ` +
				`const made = await ${TOOLS}new_session({ workspace, name: "His own", look: "trio" }); return { wrong, made };`,
		),
		"Made.",
	]);
	await world.letMake(session);
	await world.say(session, "Make a Pixi session");
	const entries = await world.entries(
		session,
		(all) => JSON.stringify(all.at(-1)?.model).includes("Made."),
		"the turn's end",
	);
	const { wrong, made } = answerOf(entries) as {
		readonly wrong: string;
		readonly made: { readonly session: SessionId };
	};
	assert.match(wrong, /there is no look "nobody"/);
	await world.where(made.session, ({ kind }) => kind === "here", "he is out by himself");
	await shown(({ wears }) => wears === "Trio", "as Trio");
});

it("goes with his session into the archive and comes back with it", async () => {
	const session = await world.session([COME, "Out."]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await shown(({ at }) => at !== null, "he is seen");
	await world.archive(session, true);
	for (let left = 100; ; left--) {
		const isGone = await shown(() => true, "nobody").then(
			() => false,
			() => true,
		);
		if (isGone) break;
		assert.ok(left > 0, "he left");
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
	await world.archive(session, false);
	await world.where(session, ({ kind }) => kind === "here", "he is here again");
	await shown(({ at }) => at !== null, "he is seen again");
});

it("makes the agent talk as his look does and as much as he is set to; quiet, a throw is no reason to speak", async () => {
	const session = await world.session([
		COME,
		"Out.",
		"Mm.",
		script(`return await ${TOOLS}set_up({ talk: "quiet", size: 1.5 })`),
		"Quiet.",
		"Hello.",
	]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await world.edit(session, (edit, ctx) => edit.change({ look: "monday" }, ctx));
	await shown(({ wears }) => wears === "Monday", "Monday");
	const settled = (words: string) =>
		world.entries(session, (all) => JSON.stringify(all.at(-1)?.model).includes(words), words);
	await world.say(session, "How are you?");
	await settled("Mm.");
	// What the words are says `character.test.ts`; here it counts that they reach the agent, and that a change does.
	const prompts = await world.prompts(session);
	assert.ok(prompts.at(-1)! > 1000, `his character is among the prompts: ${prompts.join()}`);
	await world.say(session, "Be quieter, and larger");
	const { neverRead, ...rest } = answerOf(await settled("Quiet.")) as { neverRead: string[] };
	assert.deepEqual(rest, { size: 1.5, talk: "quiet", speaks: false, voice: "missing", reads: true });
	assert.ok(neverRead.length > 0);
	await world.say(session, "Hello?");
	await settled("Hello.");
	assert.ok((await world.prompts(session)).length > prompts.length, "how much he talks is another now");
	const before = (await settled("Hello.")).length;
	const { at } = await shown((now) => now.at !== null, "he is seen");
	const [x, y] = [at![0] + 104 * 1.5, at![1] + 114 * 1.5];
	await hand({ press: [x, y] }, { drag: [x, y - 60] });
	await new Promise((resolve) => setTimeout(resolve, 60));
	await hand({ drag: [x - 200, y - 260] }, { release: true });
	await new Promise((resolve) => setTimeout(resolve, 1500));
	assert.equal((await settled("Hello.")).length, before, "nobody was told of the throw");
});

it("remembers the folder its session works in on each computer, also while it is taken in", async () => {
	const session = await world.session([COME, "Out."]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	const [first, ...none] = await world.folders(session, (now) => now.length > 0);
	assert.deepEqual(none, []);
	await world.setOut(session, false);
	await world.worksIn(session, "/tmp");
	const now = await world.folders(session, ([one]) => one?.folder !== first!.folder);
	assert.deepEqual(now, [{ ...first, folder: "/tmp" }], "one for each computer, the last");
});

it("is set up by its agent: speaking aloud, reading windows, and what it never reads", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(
			`return await ${TOOLS}set_up({ speaks: true, reads: false, neverRead: ["Slack", "slack"], mayRead: ["BITWARDEN"] })`,
		),
		"Set.",
		script(`return await ${TOOLS}set_up({})`),
		"So it is.",
	]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	const before = await world.read(session, async (read) => read.unread.value);
	assert.ok(before.includes("Bitwarden"));
	const settled = (words: string) =>
		world.entries(session, (all) => JSON.stringify(all.at(-1)?.model ?? "").includes(words), words);
	await world.say(session, "Talk out loud, stop reading my windows, never Slack, and Bitwarden is fine");
	const neverRead = [...before.filter((name) => name !== "Bitwarden"), "Slack"];
	const now = { size: 1, talk: "normal", speaks: true, voice: "missing", reads: false, neverRead };
	assert.deepEqual(answerOf(await settled("Set.")), now);
	assert.deepEqual(await world.read(session, async (read) => read.unread.value), neverRead);
	await world.say(session, "How is it set?");
	assert.deepEqual(answerOf(await settled("So it is.")), now);
});

it("has a personality of its own that its person and its agent write, and no look changes", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(
			`const { text } = await ${TOOLS}personality_read({}); return await ${TOOLS}personality_write({ text: text.slice(0, 20) + " And meaner.", why: "be meaner" })`,
		),
		"I'm meaner now.",
	]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await world.say(session, "Be meaner");
	await world.entries(session, (all) => JSON.stringify(all.at(-1)?.model ?? "").includes("I'm meaner"), "the answer");
	const now = () => world.read(session, async (read) => read.personality.value);
	const meaner = `${DEFAULT.slice(0, 20)} And meaner.`;
	assert.deepEqual(await now(), { text: meaner, isDefault: false, before: 1 });
	await world.edit(session, (edit, ctx) => edit.change({ look: "monday" }, ctx));
	assert.equal((await now()).text, meaner, "another look, the same manner");
	const set = (change: { text?: string; from?: string }) =>
		world.edit(session, (edit, ctx) => edit.setPersonality(change, ctx));
	assert.deepEqual(await set({ text: "Kind.", from: DEFAULT }), { isChanged: false, text: meaner });
	assert.deepEqual(await set({ text: "Kind.", from: meaner }), { isChanged: true, text: "Kind." });
	assert.deepEqual(await world.edit(session, (edit, ctx) => edit.backPersonality({}, ctx)), {
		isChanged: true,
		text: meaner,
	});
	await set({});
	assert.deepEqual(await now(), { text: DEFAULT, isDefault: true, before: 2 });
});

it("offers a person's saved looks to every Pixi of theirs, also to one an agent made, until they are deleted", async () => {
	const session = await world.session([
		COME,
		"Out.",
		script(
			`const workspace = ${JSON.stringify(world.pi)}; await ${TOOLS}look_change({ look: "peep", change: { colours: { red: "#80c080" } } }); ` +
				`await ${TOOLS}look_save({ name: "Frog" }); return await ${TOOLS}new_session({ workspace, name: "Another", look: "frog" });`,
		),
		"Made.",
	]);
	await world.letMake(session);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await world.say(session, "Make another, as a frog");
	const entries = await world.entries(session, (all) => JSON.stringify(all.at(-1)?.model).includes("Made."), "made");
	const other = (answerOf(entries) as { readonly session: SessionId }).session;
	const names = (of: SessionId) => world.read(of, async (read) => read.saved.value.map(({ name }) => name));
	assert.deepEqual(await names(other), ["Frog"]);
	assert.deepEqual(await world.read(other, async (read) => read.wears.value.changes.name), "Frog");
	const byHand = await world.session([]);
	await world.makePixi(byHand);
	assert.deepEqual(await names(byHand), ["Frog"], "one the person made has it too");
	await assert.rejects(
		world.edit(byHand, (edit, ctx) => edit.forget({ name: "Toad" }, ctx)),
		/no look is saved as "Toad"; there are Frog/,
	);
	await world.edit(byHand, (edit, ctx) => edit.forget({ name: "frog" }, ctx));
	assert.deepEqual([await names(session), await names(other)], [[], []]);
	assert.equal(
		await world.read(other, async (read) => read.wears.value.changes.name),
		"Frog",
		"who has it on keeps it",
	);
});

it("puts an agent's new one on the only computer with a desktop, or answers with those to choose from", async () => {
	const make = (more: string) =>
		script(`return await ${TOOLS}new_session({ workspace: ${JSON.stringify(world.pi)}, name: "Other"${more} })`);
	const only = await world.usuallyOnABox({});
	const session = await world.session([
		make(""),
		"One.",
		make(""),
		"Several.",
		make(`, machine: ${JSON.stringify(only)}`),
		"Chosen.",
	]);
	await world.letMake(session);
	const answer = async (words: string) => {
		await world.say(session, "Make one");
		return answerOf(
			await world.entries(session, (all) => JSON.stringify(all.at(-1)?.model).includes(words), words),
		) as {
			readonly session?: SessionId;
			readonly choose?: readonly { readonly name: string; readonly isOffline: boolean }[];
		};
	};
	const first = await answer("One.");
	const at = await world.where(first.session!, ({ kind }) => kind === "here", "on the only one");
	assert.equal(at.machine, "This device");
	await world.archive(first.session!, true);
	await world.usuallyOnABox({ Laptop: "macos" });
	const second = await answer("Several.");
	assert.equal(second.session, undefined);
	assert.deepEqual(
		second.choose?.map(({ name, isOffline }) => [name, isOffline]),
		[
			["Laptop", true],
			["This device", false],
		],
	);
	const third = await answer("Chosen.");
	await world.where(third.session!, ({ kind }) => kind === "here", "on the chosen one");
});

it("shows what the session does, whoever asked for it, and is done when it is", async () => {
	const slow = script('await tools.bash({ command: "sleep 2.5" }); return "ok"');
	const session = await world.session([COME, "Out.", slow, "Done."]);
	await world.say(session, "Let Pixi out");
	await world.where(session, ({ kind }) => kind === "here", "he is here");
	await shown(({ at, work }) => at !== null && work === null, "nothing to do");
	await world.say(session, "Do something that takes a while");
	await shown(({ work }) => work === "run", "it runs something");
	await shown(({ work }) => work === null, "it is done");
});
