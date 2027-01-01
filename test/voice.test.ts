// He speaks and is talked with: through a stand-in for the Voice mode plugin's door, in the real program without a desktop. What a talk
// is like (whose turn it is, what interrupts, his echo) is that plugin's; here it is when one is on and what of it reaches whom.

import assert from "node:assert/strict";
import { it } from "node:test";
import { FAKE_VOICE, type FakeTalk, fakeVoice, resetVoice, setPage, sound, speechServer } from "./fake-voice.ts";
import { hand, isPixis, script, shown, TOOLS, World } from "./world.ts";

/** A click on him. */
async function click(): Promise<void> {
	const { at: corner } = await shown((state) => state.at !== null, "he is seen");
	await hand({ press: [corner![0] + 104, corner![1] + 114] }, { release: true });
}

/** Until `test` holds, looked at ten times a second. */
async function until(test: () => boolean | Promise<boolean>, what: string): Promise<void> {
	for (let left = 100; !(await test()); left--) {
		if (left === 0) throw new Error(`never: ${what}`);
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
}
const now = async () => (await shown(() => true, "")).talk;
const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Turns `mode` on at his bubble. */
const turnOn = (mode: "talk" | "dictate") =>
	until(async () => {
		if ((await now()).mode === mode) return true;
		await hand({ button: mode });
		await pause(200);
		return (await now()).mode === mode;
	}, `${mode} is on`);

/** Begins a talk; the one the door was asked for. */
async function talks(): Promise<FakeTalk> {
	const before = fakeVoice.talks.length;
	await turnOn("talk");
	await until(() => fakeVoice.talks.length > before, "the door is asked");
	return fakeVoice.talks.at(-1)!;
}

/** A session with a creature in it, at home on the desktop. */
async function withPixi(
	answers: readonly string[],
	fn: (world: World, session: Awaited<ReturnType<World["session"]>>) => Promise<void>,
) {
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session(answers);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		await fn(world, session);
	} finally {
		assert.deepEqual(await world.close(), []);
	}
}

it("reads aloud what he is told to and what he answers, until the light, a new word or the switch stops him", async () => {
	resetVoice();
	const answers = [
		"Hello there. How are you?",
		script(`return await ${TOOLS}say({ text: "**One** moment. I look into it." })`),
		"Looking.",
		"Zeile 13. Das ist nicht gut.",
	];
	await withPixi(answers, async (world, session) => {
		assert.deepEqual(await world.read(session, (read) => world.as((ctx) => read.voiceState({}, ctx))), {
			state: "ready",
		});
		await hand({ typed: "hi" });
		await shown(({ bubble }) => bubble?.text.startsWith("Hello") === true, "his answer");
		assert.equal(fakeVoice.sayings.length, 0, "until somebody turns it on he only writes");

		await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: true }, ctx));
		await world.say(session, "Look into it");
		await until(() => fakeVoice.sayings.length === 1, "he reads it");
		const [first] = fakeVoice.sayings;
		const { markdown, most, person } = first!;
		assert.deepEqual(
			[markdown, most, person, first!.session],
			["**One** moment. I look into it.", 700, world.owner.person, session],
		);
		first!.play(...sound(20));
		await shown(({ speaks }) => speaks, "he speaks");
		await click();
		await shown(({ speaks, bubble }) => speaks && bubble === null, "a click only closes his bubble");
		await hand({ button: "talk" });
		await shown(({ speaks }) => !speaks, "the light stops him");
		await until(() => first!.isStopped, "the door is told, too");
		first!.play(...sound(20));
		await pause(300);
		assert.equal((await shown(() => true, "")).speaks, false, "what comes late is dropped");

		await hand({ typed: "und jetzt?" });
		await until(() => fakeVoice.sayings.length === 2, "he answers aloud");
		const second = fakeVoice.sayings[1]!;
		assert.equal(second.markdown, "Zeile 13. Das ist nicht gut.");
		second.play(...sound(20));
		await shown(({ speaks }) => speaks, "he speaks");
		await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: false }, ctx));
		await shown(({ speaks }) => !speaks, "the switch stops him in the middle");
		await until(() => second.isStopped, "and the door");
	});
});

for (const [state, voice, words] of [
	["no plugin", "missing", "I can't talk: the voice plugin is missing or turned off."],
	["an old plugin", "missing", "I can't talk: your voice plugin is too old for me."],
	["unasked", "unset", "I can't talk yet: speech isn't set up on this Pi."],
	["failed", "unset", "I can't talk yet: speech isn't set up on this Pi."],
	["downloading", "going", "I can't talk yet: speech is still downloading."],
] as const)
	it(`writes only with speech like this: ${state}; he opens no microphone, and says what it takes`, async () => {
		resetVoice();
		if (state === "no plugin") fakeVoice.hasDoor = false;
		else if (state === "an old plugin") fakeVoice.hasTalk = false;
		else fakeVoice.state = state;
		await withPixi(["Fine."], async (world, session) => {
			assert.deepEqual(await world.read(session, (read) => world.as((ctx) => read.voiceState({}, ctx))), {
				state: voice,
			});
			await hand({ typed: "hi" });
			await shown(({ bubble }) => bubble?.text === "Fine.", "his answer in the bubble");
			// What he thinks about goes first.
			await shown(({ face }) => face !== "think", "he is through with it");
			for (const button of ["talk", "dictate"]) {
				await hand({ button });
				await shown(
					({ bubble, face }) => bubble?.text === words && face === "sad",
					"what is missing, each time one presses",
				);
				await shown(({ face }) => face !== "sad", "and is himself again");
				const { talk } = await shown(() => true, "");
				assert.deepEqual(
					[talk.mode, talk.mic, fakeVoice.talks.length, fakeVoice.rooms.length],
					["write", false, 0, 0],
				);
			}
			if (state === "no plugin") return;
			// There by now, and nobody has told his body yet: the press that asks turns it on.
			Object.assign(fakeVoice, { state: "ready", hasTalk: true });
			await hand({ button: "talk" });
			await until(() => fakeVoice.talks.length === 1, "he is talked with");
			assert.equal((await now()).mic, true);
		});
	});

it("is talked with: what the microphone hears goes there, what was said to the session, sound, face and words to him", async () => {
	resetVoice();
	await withPixi(["It is noon.", "As you like."], async (world, session) => {
		await hand({ mic: 640 });
		assert.equal(fakeVoice.talks.length, 0, "nobody hears anything before it is turned on");
		const talk = await talks();
		const { start } = talk;
		assert.deepEqual([start.session, start.person, start.language], [session, world.owner.person, undefined]);
		start.phase("listening");
		await until(async () => (await now()).phase === "listening", "he listens");
		assert.match(
			(await shown(({ light }) => light !== null, "the light")).light!,
			/Listening, mic: true, voice: true/,
		);
		await hand({ mic: 640 });
		await until(() => talk.heard === 640, "what the microphone hears");

		start.phase("hearing");
		start.words({ mine: "what time", answer: "", thinks: false, done: false });
		await click();
		await shown(({ bubble }) => bubble?.mine === "what time", "the words stand in his bubble while they are said");
		await start.send("What time is it?", "0199b2a0-0000-7000-8000-000000000001");
		const all = await world.entries(
			session,
			(entries) => JSON.stringify(entries.at(-1)?.model ?? "").includes("It is noon"),
			"the answer",
		);
		const mine = all.find(isPixis);
		assert.match(
			JSON.stringify(mine?.model),
			/Spoken: What time is it\?/,
			"it is his message, and says that it was spoken",
		);
		start.words({ mine: "What time is it?", answer: "It is **no", thinks: false, done: false });
		start.phase("speaking");
		start.play(...sound(20));
		await shown(
			({ speaks, bubble }) => speaks && bubble?.text.startsWith("It is") === true,
			"he speaks and shows it",
		);
		await click();
		await shown(({ bubble, speaks }) => bubble === null && speaks, "closed, it goes on");
		start.words({ mine: "What time is it?", answer: "It is **noon**.", thinks: false, done: true });
		await pause(400);
		assert.equal((await shown(() => true, "")).bubble, null, "he is heard, so his bubble stays closed");
		start.hush();
		await shown(({ speaks }) => !speaks, "interrupted, he is quiet");

		await hand({ button: "voice" });
		await until(() => talk.calls.some(([name, on]) => name === "mute" && on === true), "muted");
		start.words({ mine: "And now?", answer: "As", thinks: false, done: false });
		await pause(300);
		assert.equal((await shown(() => true, "")).bubble, null, "not before it is whole");
		start.words({ mine: "And now?", answer: "As you like.", thinks: false, done: true });
		await shown(
			({ bubble }) => bubble?.text === "As you like." && bubble.mine === "And now?",
			"his bubble opens with it",
		);
		await click();
		await shown(({ bubble }) => bubble === null, "closed");
		start.words({ mine: "And now?", answer: "As you like.", thinks: false, done: true });
		await pause(400);
		assert.equal((await shown(() => true, "")).bubble, null, "and it opens for an answer once");

		await hand({ button: "mic" }, { mic: 640 });
		await until(() => talk.calls.some(([name]) => name === "deaf"), "the microphone is closed");
		assert.equal(talk.heard, 640);
		await hand({ typed: "I write this" });
		await until(
			() => talk.calls.some(([name, text]) => name === "typed" && text === "I write this"),
			"what is written counts, too",
		);
		assert.ok(talk.calls.findIndex(([name]) => name === "cut") < talk.calls.findIndex(([name]) => name === "typed"));
		assert.equal(fakeVoice.talks.length, 1, "all in one talk");

		await hand({ hidden: true });
		await pause(1200);
		await hand({ hidden: false });
		await pause(300);
		assert.deepEqual([(await now()).mode, talk.isOver], ["talk", false], "on the way to another desktop it goes on");
		await hand({ locked: true });
		await until(() => talk.isOver, "locked, it ends");
		await hand({ locked: false });
		await pause(1200);
		assert.equal((await now()).mode, "write", "it doesn't begin again by itself");
	});
});

it("says besides his answers what the agent tells him, in the same talk", async () => {
	resetVoice();
	await withPixi([script(`return await ${TOOLS}say({ text: "A moment." })`), "Done."], async (world, session) => {
		const talk = await talks();
		await world.say(session, "Look into it");
		await until(() => talk.calls.some(([name, text]) => name === "say" && text === "A moment."), "he says it");
		assert.equal(fakeVoice.sayings.length, 0, "not beside it");
	});
});

it("ends with its button, and with everything that takes him away", async () => {
	resetVoice();
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session([]);
		await world.makePixi(session);
		const begins = async () => {
			await world.where(session, ({ kind }) => kind === "here", "he is here");
			return talks();
		};
		const ends = async (what: string, act: () => Promise<unknown>) => {
			const talk = await begins();
			await act();
			await until(() => talk.isOver, what);
		};
		await ends("its button", () => hand({ button: "talk" }));
		await ends("he is hidden", () => world.setOut(session, false));
		await world.setOut(session, true);
		await ends("his computer is gone", () => hand({ dies: true }).catch(() => {}));
		await ends("he is another version", () => world.update());
		await ends("he moved away", () => world.worksNowhere(session));
	} finally {
		await world.close();
	}
});

for (const [why, words] of [
	["page", "I stopped: somebody is talking in Pi."],
	["mayNot", "I stopped: you may no longer write here."],
	["taken", "Somebody else is talking with this agent."],
	["gone", "I lost my voice."],
	["failed", "That didn't work"],
] as const)
	it(`says why a talk can't begin, or ended by itself: ${why}`, async () => {
		resetVoice();
		await withPixi([], async () => {
			fakeVoice.begins = why;
			await hand({ button: "talk" });
			await until(async () => {
				if (fakeVoice.talks.length === 0) await hand({ button: "talk" });
				return fakeVoice.talks.length > 0;
			}, "the door is asked");
			await shown(({ bubble, talk }) => bubble?.text.startsWith(words) === true && talk.mode === "write", "why not");
			fakeVoice.begins = "talk";
			const talk = await talks();
			talk.start.ended(why);
			await shown(
				({ bubble, talk: { mode } }) => bubble?.text.startsWith(words) === true && mode === "write",
				"why it ended",
			);
			await until(() => talk.isOver, "and nothing is left of it");
			talk.start.words({ mine: "late", answer: "late", thinks: false, done: true });
			talk.start.play(...sound(5));
			await pause(300);
			const { bubble, speaks } = await shown(() => true, "");
			assert.deepEqual([bubble?.mine === "late", speaks], [false, false], "what comes after the end is dropped");
		});
	});

it("is turned off while it still begins, and a fault of the door isn't his end", async () => {
	resetVoice();
	await withPixi([], async () => {
		fakeVoice.begins = "hangs";
		const talk = await talks();
		await hand({ button: "talk" });
		await until(() => talk.isOver, "nothing stays open");
		assert.equal((await now()).mode, "write");
		fakeVoice.begins = "throws";
		await hand({ button: "talk" });
		await shown(({ bubble }) => bubble?.text.startsWith("That didn't work") === true, "he says so");
	});
});

it("goes on with the new door where the Voice mode plugin is replaced in the middle", async () => {
	resetVoice();
	await withPixi([], async () => {
		const talk = await talks();
		talk.start.phase("listening");
		await hand({ button: "voice" });
		await until(() => talk.calls.some(([name]) => name === "mute"), "muted");
		fakeVoice.hasTalk = false;
		talk.start.ended("replaced");
		await pause(700);
		assert.equal((await now()).mode, "talk", "nobody ended it");
		// Back, it isn't ready at once.
		Object.assign(fakeVoice, { hasTalk: true, begins: "missing" });
		await until(() => fakeVoice.talks.length >= 3, "the new door is asked, more than once");
		assert.equal((await now()).mode, "talk", "and nobody is told of it");
		fakeVoice.begins = "talk";
		await until(() => fakeVoice.talks.at(-1)!.calls.length > 0, "it runs the talk");
		const next = fakeVoice.talks.at(-1)!;
		await until(() => next.calls.some(([name, on]) => name === "mute" && on === true), "muted he stays");
		await hand({ mic: 640 });
		await until(() => next.heard === 640, "and is heard by it");
		assert.ok(talk.isOver);
	});
});

it("writes what is dictated into his field, also with the bubble closed, and sends it only when told to", async () => {
	const speech = await speechServer();
	try {
		await withPixi(["Noted."], async () => {
			await turnOn("dictate");
			await until(async () => (await now()).phase === "listening", "he listens");
			speech.begins();
			speech.says("buy milk");
			speech.ends("Buy milk.");
			speech.begins();
			speech.ends("And bread.");
			await click();
			await shown(({ bubble }) => bubble?.draft === "Buy milk. And bread.", "both stand in the field");
			await hand({ button: "send" });
			await shown(({ bubble }) => bubble?.text === "Noted." && bubble.mine === "Buy milk. And bread.", "the answer");
			assert.deepEqual([(await now()).mode, fakeVoice.talks.length], ["dictate", 0]);
			await hand({ button: "dictate" });
			await until(() => speech.open() === 0, "it ends with its button");

			await turnOn("dictate");
			await until(() => speech.open() === 1, "on again");
			setPage(true);
			await shown(
				({ bubble }) => bubble?.text.startsWith("I stopped: somebody is talking in Pi.") === true,
				"the page goes first",
			);
			await until(() => speech.open() === 0, "and he leaves");
			setPage(false);
			await pause(1200);
			assert.equal((await now()).mode, "write", "he waits for a click");
		});
	} finally {
		speech.close();
	}
});
