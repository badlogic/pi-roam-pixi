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
