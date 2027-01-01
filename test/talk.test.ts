// How a talk reads an answer aloud: which sentences go to the room together, and what counts as heard when somebody talks over it.

import assert from "node:assert/strict";
import { afterEach, beforeEach, it, mock } from "node:test";
import { Talk } from "../talk.ts";

/** The room, as far as a talk uses it. */
class Room extends EventTarget {
	readonly readyState = WebSocket.OPEN;
	readonly asked: { readonly type: string; readonly id: string; readonly text: string }[] = [];
	send(data: string | Uint8Array): void {
		if (typeof data === "string") this.asked.push(JSON.parse(data));
	}
	close(): void {}
	tell(data: object | ArrayBuffer): void {
		const event = new MessageEvent("message", { data: data instanceof ArrayBuffer ? data : JSON.stringify(data) });
		this.dispatchEvent(event);
	}
	/** So many seconds of sound for what was asked as `id`. */
	sounds(id: string, seconds: number): void {
		this.tell({ type: "tts_start", id, sampleRate: 1000 });
		const pad = id.length % 2;
		const frame = new Uint8Array(2 + id.length + pad + seconds * 2000);
		frame.set([1, id.length, ...Buffer.from(id, "ascii")]);
		this.tell(frame.buffer);
	}
	get said() {
		return this.asked.filter(({ type }) => type === "speak");
	}
}

let room: Room;
let talk: Talk;
let hushed = 0;
const sent: string[] = [];
beforeEach(() => {
	mock.timers.enable({ apis: ["Date", "setTimeout"], now: 1_000_000 });
	room = new Room();
	hushed = 0;
	sent.length = 0;
	const nothing = () => {};
	talk = new Talk({
		socket: room as unknown as WebSocket,
		ears: { play: nothing, hush: () => void hushed++ },
		send: async (text) => void sent.push(text),
		stop: async () => ({ restored: [] }),
		shows: nothing,
		exchange: nothing,
		name: "test",
		ended: nothing,
		log: nothing,
	});
	talk.follow({ entries: [], docs: {} });
});
afterEach(() => {
	talk.close();
	mock.timers.reset();
});

/** His answer as far as it is written. */
const writes = (text: string, key = 1) =>
	talk.follow({
		entries: [],
		docs: {
			"pi.live": {
				run: {},
				generation: { message: { role: "assistant", timestamp: key, content: [{ type: "text", text }] } },
			},
		},
	});
const texts = () => room.said.map(({ text }) => text);

it("says what is there of an answer as one text, up to three sentences, and the rest one by one", () => {
	writes("It is noon. The sun is high. Nobody is about. The dog sleeps. The cat, too. I would");
	assert.deepEqual(texts(), ["It is noon. The sun is high. Nobody is about.", "The dog sleeps.", "The cat, too."]);
	assert.equal(new Set(room.said.map(({ id }) => id)).size, 3, "each asked for once");
});

it("doesn't keep the first sentence waiting for a second", () => {
	writes("It is noon. The");
	assert.deepEqual(texts(), ["It is noon."], "one that is there goes at once");
	writes("It is noon. The sun is high. Nobody is about. The");
	assert.deepEqual(
		texts(),
		["It is noon.", "The sun is high.", "Nobody is about."],
		"behind one being said each goes alone",
	);
	for (const { id } of room.said) room.tell({ type: "tts_done", id });
	writes("It is noon. The sun is high. Nobody is about. The dog sleeps. The cat, too. I");
	assert.equal(texts().at(-1), "The dog sleeps. The cat, too.", "quiet again, what is there goes together");
});

it("never puts two answers into one text", () => {
	talk.say(["One moment."]);
	for (const { id } of room.said) room.tell({ type: "tts_done", id });
	room.tell({ type: "speech_start" });
	writes("First. Done. ", 1);
	talk.say(["Something else."]);
	assert.equal(texts().length, 1, "nothing is said into what somebody says");
	room.tell({ type: "speech_end" });
	room.tell({ type: "final", text: "" });
	assert.ok(
		texts().includes("First. Done.") && texts().includes("Something else."),
		`each by itself: ${texts().join(" | ")}`,
	);
});

it("is cut at once in the middle of three sentences, and only what was played counts as heard", async () => {
	writes("The red house stands alone. A bridge leads over the river. Seven lanterns burn at night. And then");
	assert.equal(texts().length, 1);
	const { id } = room.said[0]!;
	room.sounds(id, 9);
	mock.timers.tick(3000);
	// Two words of the third sentence, which nobody has heard yet: no echo of his, but somebody's own.
	room.tell({ type: "speech_start" });
	room.tell({ type: "interim", text: "please wait and tell me something else" });
	assert.equal(hushed, 1, "quiet with the first words over his");
	assert.ok(
		room.asked.some(({ type }) => type === "cancel"),
		"and the room stops, too",
	);
	room.tell({ type: "speech_end" });
	room.tell({ type: "final", text: "please wait and tell me something else", silence: 0.5 });
	await Promise.resolve();
	room.tell({ type: "speech_start" });
	room.tell({ type: "speech_end" });
	room.tell({ type: "final", text: "Seven lanterns", silence: 0.5 });
	mock.timers.tick(5000);
	for (let i = 0; i < 20; i++) await Promise.resolve();
	assert.ok(sent.join(" ").includes("Seven lanterns"), `what he never said is no echo: ${sent.join(" | ")}`);
	const before = texts().length;
	room.sounds(id, 1);
	writes(
		"The red house stands alone. A bridge leads over the river. Seven lanterns burn at night. And then more. Done.",
	);
	assert.equal(texts().length, before, "what was cut off isn't said later");
});
