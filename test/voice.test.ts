// He speaks: through a stand-in for the Voice mode plugin and its speech server, in the real program without a desktop.

import assert from "node:assert/strict";
import { it } from "node:test";
import { languageOf, spokenOf } from "../voice.ts";
import { FAKE_VOICE, fakeVoice, speechServer } from "./fake-voice.ts";
import { hand, script, shown, TOOLS, World } from "./world.ts";

it("reads no code, no tables and no addresses, and no more than his bubble shows", () => {
	assert.deepEqual(
		spokenOf("Fine. See [the page](https://a.b/c) or https://a.b.\n\n```js\nlet x = 1;\n```\n| a | b |\n\nDone."),
		["Fine.", "See the page or a link", "Done."],
	);
	assert.ok(spokenOf("This sentence is one of many. ".repeat(100)).join(" ").length <= 700);
	assert.deepEqual(spokenOf("```\nonly code\n```"), []);
	assert.equal(languageOf("Zeile 13. Da steht die Temperatur in Anführungszeichen."), "de");
	assert.equal(languageOf("Line 13. The temperature is in quotes."), "en");
});

it("says aloud what he is told to and what he answers, until a click, a new word or the switch stops him", async () => {
	const speech = await speechServer();
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session([
			"Hello there. How are you?",
			script(`return await ${TOOLS}say({ text: "One moment. I look into it. It takes a while. Then I tell you." })`),
			"Looking.",
			"Zeile 13. Das ist nicht gut.",
		]);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		assert.deepEqual(await world.read(session, (read) => world.as((ctx) => read.voiceState({}, ctx))), {
			state: "ready",
		});
		await hand({ typed: "hi" });
		await shown(({ bubble }) => bubble?.text.startsWith("Hello") === true, "his answer");
		assert.deepEqual([speech.said, fakeVoice.rooms.length], [[], 0], "until somebody turns it on he only writes");

		await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: true }, ctx));
		await world.say(session, "Look into it");
		await shown(({ speaks }) => speaks, "he speaks");
		assert.deepEqual(speech.said, ["One moment.", "I look into it.", "It takes a while.", "Then I tell you."]);
		const { at } = await shown((now) => now.at !== null, "he is seen");
		await hand({ press: [at![0] + 104, at![1] + 114] }, { release: true });
		await shown(({ speaks }) => !speaks, "a click stops him");
		for (let left = 50; speech.cancels === 0 && left > 0; left--)
			await new Promise((resolve) => setTimeout(resolve, 100));
		assert.equal(speech.cancels, 1, "the speech server is told, too");

		speech.said.length = 0;
		await hand({ typed: "und jetzt?" });
		await shown(({ speaks }) => speaks, "he answers aloud");
		assert.deepEqual(speech.said, ["Zeile 13.", "Das ist nicht gut."]);
		assert.deepEqual(
			fakeVoice.rooms.map(({ person }) => person.language),
			["en", "de"],
		);
		await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: false }, ctx));
		await shown(({ speaks }) => !speaks, "the switch stops him in the middle");
		await world.archive(session, true);
		for (let left = 50; speech.open() > 0 && left > 0; left--)
			await new Promise((resolve) => setTimeout(resolve, 100));
		assert.equal(speech.open(), 0, "gone, he leaves no room open");
	} finally {
		speech.close();
		assert.deepEqual(await world.close(), []);
	}
});

it("works as before without the plugin or before speech is set up, and says what is missing", async () => {
	const world = await World.open();
	try {
		const session = await world.session(["Fine."]);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		assert.deepEqual(await world.read(session, (read) => world.as((ctx) => read.voiceState({}, ctx))), {
			state: "missing",
		});
		await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: true }, ctx));
		await hand({ typed: "hi" });
		await shown(({ bubble }) => bubble?.text === "Fine.", "his answer in the bubble");
	} finally {
		assert.deepEqual(await world.close(), []);
	}
});

/** Until `test` holds, looked at ten times a second. */
async function until(test: () => boolean | Promise<boolean>, what: string): Promise<void> {
	for (let left = 100; !(await test()); left--) {
		if (left === 0) throw new Error(`never: ${what}`);
		await new Promise((resolve) => setTimeout(resolve, 100));
	}
}
const SWITCH = { talk: 0, mic: 1, voice: 2, end: 3 } as const;

it("is talked with: what is said arrives, the answer is read, real words over it stop him, noise doesn't", async () => {
	const speech = await speechServer();
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session([
			"It is noon. The sun is high. Nobody is about. The dog sleeps. The cat, too. I would do the same.",
			"Then not.",
			"As you like.",
		]);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		const phase = () => world.read(session, async (read) => read.conversing.value.phase);
		await hand({ mic: 640 });
		assert.equal(speech.open(), 0, "nobody hears anything before it is turned on");
		await until(async () => {
			await hand({ switch: SWITCH.talk });
			return (await phase()) !== "off";
		}, "somebody turned it on at his side");
		await until(async () => (await phase()) === "listening", "he listens");
		assert.deepEqual((await shown(({ bar }) => bar?.[0] === true, "the switches")).bar, [
			true,
			true,
			false,
			true,
			false,
		]);
		await hand({ mic: 640 });
		await until(() => speech.listened === 640, "what the microphone hears goes to the room");

		speech.begins();
		await shown(({ bar }) => bar?.[4] === true, "he shows that he hears somebody");
		speech.says("what time");
		speech.ends("What time is it?");
		await until(() => speech.said.length === 6, "the answer is read sentence by sentence");
		assert.equal(speech.said[1], "The sun is high.");
		await shown(({ speaks }) => speaks, "he speaks");
		// A cough, and his own echo.
		speech.begins();
		speech.ends("");
		speech.begins();
		speech.says("the sun is high nobody");
		speech.ends("The sun is high. Nobody is about.");
		await new Promise((resolve) => setTimeout(resolve, 500));
		assert.equal((await shown(() => true, "")).speaks, true, "neither stops him");
		speech.begins();
		speech.says("no wait please tell me something else entirely");
		await shown(({ speaks }) => !speaks, "words over his do");
		speech.ends("No wait, please tell me something else entirely.");
		await until(() => speech.said.length === 7, "and are answered");
		assert.equal(speech.said[6], "Then not.");

		await hand({ switch: SWITCH.voice });
		await shown(({ bar, speaks }) => bar?.[3] === false && !speaks, "muted");
		speech.begins();
		speech.ends("And now?");
		await shown(({ bubble }) => bubble?.text === "As you like.", "he still writes");
		assert.equal(speech.said.length, 7, "but says nothing");
		await hand({ switch: SWITCH.mic }, { mic: 640 });
		await shown(({ bar }) => bar?.[1] === false, "the microphone is closed");
		assert.equal(speech.listened, 640);
		assert.deepEqual(await world.read(session, async (read) => ({ ...read.conversing.value, phase: "" })), {
			on: true,
			mic: false,
			voice: false,
			phase: "",
		});

		await hand({ hidden: true });
		await until(async () => (await phase()) === "off", "locked, it ends");
		await until(() => speech.open() === 0, "and leaves the room");
		await hand({ hidden: false });
		await new Promise((resolve) => setTimeout(resolve, 1500));
		assert.equal(await phase(), "off", "it doesn't begin again by itself");
	} finally {
		speech.close();
		assert.deepEqual(await world.close(), []);
	}
});

for (const version of ["0.4.0", "0.4.1"] as const)
	it(`leaves the conversation to the page of Pi when somebody talks there, and waits for a click (voice ${version})`, async () => {
		const speech = await speechServer(version);
		const page = (on: boolean) => (version === "0.4.0" ? speech.share(on ? 2 : 1) : speech.watch(on));
		const world = await World.open([FAKE_VOICE]);
		try {
			const session = await world.session(["Fine."]);
			await world.makePixi(session);
			await world.where(session, ({ kind }) => kind === "here", "he is here");
			const phase = () => world.read(session, async (read) => read.conversing.value.phase);
			await world.edit(session, (edit, ctx) => edit.converse({ on: true, mic: true, voice: true }, ctx));
			await until(async () => (await phase()) === "listening", "it is on, from his tab");
			assert.match(fakeVoice.rooms.at(-1)!.room, version === "0.4.0" ? /^p2-roam-/ : /^p2-pixi-/);
			page(true);
			await until(async () => (await phase()) === "off", "the page comes in: he leaves");
			await shown(
				({ bubble }) => bubble?.text.startsWith("Somebody talks or dictates in Pi") === true,
				"and says why",
			);
			await world.edit(session, (edit, ctx) => edit.converse({ on: true, mic: true, voice: true }, ctx));
			await until(() => speech.open() === 0, "he does not begin while it is there");
			await until(async () => (await phase()) === "off", "off");
			await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: true }, ctx));
			await hand({ typed: "hi" });
			await shown(({ bubble }) => bubble?.text === "Fine.", "he writes his answer");
			await new Promise((resolve) => setTimeout(resolve, 500));
			assert.deepEqual(speech.said, [], "but doesn't read it into what somebody says there");
			page(false);
			await new Promise((resolve) => setTimeout(resolve, 1500));
			assert.equal(await phase(), "off", "he waits for a click");
			await world.edit(session, (edit, ctx) => edit.converse({ on: true, mic: true, voice: true }, ctx));
			await until(async () => (await phase()) === "listening", "and listens again");
		} finally {
			speech.close();
			assert.deepEqual(await world.close(), []);
		}
	});
