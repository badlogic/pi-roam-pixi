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

it("says aloud what he is told to and what he answers, until the light, a new word or the switch stops him", async () => {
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
		assert.deepEqual(speech.said, ["One moment. I look into it. It takes a while.", "Then I tell you."]);
		await click();
		await shown(({ speaks, bubble }) => speaks && bubble === null, "a click only closes his bubble");
		await hand({ button: "talk" });
		await shown(({ speaks }) => !speaks, "the light stops him");
		for (let left = 50; speech.cancels === 0 && left > 0; left--)
			await new Promise((resolve) => setTimeout(resolve, 100));
		assert.equal(speech.cancels, 1, "the speech server is told, too");

		speech.said.length = 0;
		await hand({ typed: "und jetzt?" });
		await shown(({ speaks }) => speaks, "he answers aloud");
		assert.deepEqual(speech.said, ["Zeile 13. Das ist nicht gut."]);
		assert.deepEqual(
			fakeVoice.rooms.map(({ person }) => person.language),
			["en", "de"],
		);
		assert.ok(
			(await world.prompts(session)).slice(1).some((chars) => chars > 150),
			"the agent is told to write for the ear",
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
/** Turns `mode` on at his bubble, as soon as his body knows that there is speech. */
const turnOn = (mode: "talk" | "dictate") =>
	until(async () => {
		await hand({ button: mode });
		return (await shown(() => true, "")).talk.mode === mode;
	}, `${mode} is on`);
const now = async () => (await shown(() => true, "")).talk;

it("is talked with: what is said arrives, the answer is read, real words over it stop him, noise doesn't", async () => {
	// Here he tells the agent himself that it is talked with.
	const speech = await speechServer("0.4.1");
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session([
			"It is noon. The sun is high. Nobody is about. The dog sleeps. The cat, too. I would do the same.",
			"Then not.",
			"As you like.",
		]);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		await hand({ mic: 640 });
		assert.equal(speech.open(), 0, "nobody hears anything before it is turned on");
		await turnOn("talk");
		await until(async () => (await now()).phase === "listening", "he listens");
		assert.match(
			(await shown(({ light }) => light !== null, "the light")).light!,
			/Listening, mic: true, voice: true/,
		);
		await hand({ mic: 640 });
		await until(() => speech.listened === 640, "what the microphone hears goes to the room");

		speech.begins();
		await shown(({ talk }) => talk.phase === "hearing", "he shows that he hears somebody");
		speech.says("what time");
		await click();
		await shown(
			({ bubble }) => bubble?.mine === "what time",
			"opened, the bubble shows the words while they are said",
		);
		speech.ends("What time is it?");
		const whole = "It is noon. The sun is high. Nobody is about. The dog sleeps. The cat, too. I would do the same.";
		await until(() => speech.said.join(" ") === whole, "the whole answer is read, in its order");
		const asked = speech.said.length;
		const { bubble } = await shown(({ speaks, bubble }) => speaks && bubble?.text !== "", "he speaks");
		assert.deepEqual([bubble?.mine, bubble?.text.slice(0, 11)], ["What time is it?", "It is noon."]);
		await click();
		await shown(
			({ bubble, speaks, talk }) => bubble === null && speaks && talk.mode === "talk",
			"closed, it goes on",
		);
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
		await until(() => speech.said.length === asked + 1, "and are answered");
		assert.equal(speech.said.at(-1), "Then not.");
		assert.equal((await shown(({ speaks }) => speaks, "he says it")).bubble, null, "and his bubble stays closed");

		await hand({ button: "voice" });
		await shown(
			({ talk, speaks, light }) => !talk.voice && !speaks && light?.includes("voice: false") === true,
			"muted",
		);
		speech.begins();
		speech.ends("And now?");
		await shown(
			({ bubble }) => bubble?.text === "As you like." && bubble.mine === "And now?",
			"his bubble opens with it",
		);
		assert.equal(speech.said.length, asked + 1, "but he says nothing");
		await hand({ button: "mic" }, { mic: 640 });
		await shown(({ talk }) => !talk.mic, "the microphone is closed");
		assert.equal(speech.listened, 640);

		const told = await world.prompts(session);

		await hand({ hidden: true });
		await new Promise((resolve) => setTimeout(resolve, 1500));
		await hand({ hidden: false });
		await new Promise((resolve) => setTimeout(resolve, 300));
		assert.deepEqual([(await now()).mode, speech.open()], ["talk", 1], "on the way to another desktop it goes on");
		await hand({ locked: true });
		await until(async () => (await now()).mode === "write", "locked, it ends");
		await until(() => speech.open() === 0, "and leaves the room");
		await hand({ locked: false });
		await new Promise((resolve) => setTimeout(resolve, 1500));
		assert.equal((await now()).mode, "write", "it doesn't begin again by itself");
		await world.say(session, "Bye");
		await until(
			async () => (await world.prompts(session)).length > told.length,
			"that the agent was talked with went with the talk",
		);
	} finally {
		speech.close();
		assert.deepEqual(await world.close(), []);
	}
});

it("has the door tell the agent that it is talked with, for as long as the talk, whatever ends it", async () => {
	const speech = await speechServer();
	const world = await World.open([FAKE_VOICE]);
	const isHeld = (many: number, what: string) => until(() => fakeVoice.held.size === many, what);
	try {
		const session = await world.session(["One.", "Two.", "Three."]);
		await world.makePixi(session);
		const isHere = () => world.where(session, ({ kind }) => kind === "here", "he is here");
		const talks = async () => {
			await isHere();
			await turnOn("talk");
			await until(async () => (await now()).phase === "listening", "he listens");
			assert.equal(fakeVoice.held.size, 1, "the agent is told before the first word");
		};
		await talks();
		const [asked] = fakeVoice.asked as { session: string; conversation: string; person: string; language?: string }[];
		assert.deepEqual(asked, { session, conversation: asked!.conversation, person: world.owner.person });
		speech.begins();
		speech.ends("Hello?");
		await until(() => speech.said.length === 1, "the answer is read");
		assert.equal(fakeVoice.held.size, 1, "it lasts from word to word");
		await hand({ button: "mic" });
		await hand({ button: "voice" });
		await shown(({ talk }) => !talk.mic && !talk.voice, "muted");
		assert.deepEqual([fakeVoice.held.size, fakeVoice.asked.length], [1, 1], "muted it is still a talk, and the same");

		await hand({ button: "talk" });
		await isHeld(0, "its button ends it");
		await turnOn("dictate");
		await until(async () => (await now()).phase === "listening", "he listens");
		assert.equal(fakeVoice.held.size, 0, "dictating isn't talking");
		await hand({ button: "dictate" });
		await until(async () => (await now()).mode === "write", "it ends");

		await talks();
		await world.setOut(session, false);
		await isHeld(0, "he is hidden");
		await world.setOut(session, true);
		await talks();
		await hand({ dies: true }).catch(() => {});
		await isHeld(0, "his computer is gone");
		await talks();
		const other = { somebody: "else" };
		fakeVoice.held.add(other);
		await world.worksNowhere(session);
		await until(
			() => fakeVoice.held.size === 1 && fakeVoice.held.has(other),
			"he moved away, and what others hold stays",
		);
		fakeVoice.held.delete(other);
	} finally {
		speech.close();
		await world.close();
	}
});

it("lets go of it when the plugin is replaced, and ends the talk of somebody who may no longer write", async () => {
	const speech = await speechServer();
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session([]);
		const takeRight = await world.somebodysPixi(session);
		const talks = async () => {
			await world.where(session, ({ kind }) => kind === "here", "he is here");
			await turnOn("talk");
			await until(async () => (await now()).phase === "listening", "he listens");
			assert.equal(fakeVoice.held.size, 1);
		};
		await talks();
		await world.update();
		await until(() => fakeVoice.held.size === 0, "another version of him begins without a talk");
		await talks();
		await takeRight();
		await until(async () => (await now()).mode === "write", "it ends");
		await shown(({ bubble }) => bubble?.text.startsWith("You may no longer write") === true, "and he says why");
		assert.deepEqual([fakeVoice.held.size, speech.open()], [0, 0]);
	} finally {
		speech.close();
		await world.close();
	}
});

for (const door of ["refuses", "hangs"] as const)
	it(`talks also where the door ${door}`, async () => {
		const speech = await speechServer();
		fakeVoice.speaking = door;
		const world = await World.open([FAKE_VOICE]);
		try {
			const session = await world.session(["Still here."]);
			await world.makePixi(session);
			await world.where(session, ({ kind }) => kind === "here", "he is here");
			const began = Date.now();
			await turnOn("talk");
			await until(async () => (await now()).phase === "listening", "he listens");
			assert.ok(Date.now() - began < 6000, "and nobody waits long for it");
			speech.begins();
			speech.ends("Are you there?");
			await until(() => speech.said.length === 1, "he answers");
			assert.deepEqual(
				[fakeVoice.asked.length, fakeVoice.held.size],
				[1, 0],
				"asked once, and not by the old way either",
			);
		} finally {
			speech.close();
			await world.close();
		}
	});

it("writes what is dictated into his field, also with the bubble closed, and sends it only when told to", async () => {
	const speech = await speechServer();
	const world = await World.open([FAKE_VOICE]);
	try {
		const session = await world.session(["Noted."]);
		await world.makePixi(session);
		await world.where(session, ({ kind }) => kind === "here", "he is here");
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
		assert.deepEqual([(await now()).mode, speech.said], ["dictate", []]);
		await hand({ button: "dictate" });
		await until(() => speech.open() === 0, "it ends with its button");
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
			const isOff = async () => (await now()).mode === "write";
			await turnOn("talk");
			await until(async () => (await now()).phase === "listening", "it is on, from his tab");
			assert.match(fakeVoice.rooms.at(-1)!.room, version === "0.4.0" ? /^p2-roam-/ : /^p2-pixi-/);
			page(true);
			await until(async () => await isOff(), "the page comes in: he leaves");
			await shown(
				({ bubble }) => bubble?.text.startsWith("Somebody talks or dictates in Pi") === true,
				"and says why",
			);
			await hand({ button: "talk" });
			await until(() => speech.open() === 0, "he does not begin while it is there");
			await until(async () => await isOff(), "off");
			await world.edit(session, (edit, ctx) => edit.setSpeaks({ speaks: true }, ctx));
			await hand({ typed: "hi" });
			await shown(({ bubble }) => bubble?.text === "Fine.", "he writes his answer");
			await new Promise((resolve) => setTimeout(resolve, 500));
			assert.deepEqual(speech.said, [], "but doesn't read it into what somebody says there");
			page(false);
			await new Promise((resolve) => setTimeout(resolve, 1500));
			assert.ok(await isOff(), "he waits for a click");
			await turnOn("talk");
			await until(async () => (await now()).phase === "listening", "and listens again");
		} finally {
			speech.close();
			assert.deepEqual(await world.close(), []);
		}
	});
