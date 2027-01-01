// What the tests say for the Voice mode plugin's stand-in (`fake-voice/`): what its door does, which talks and readings it was asked for,
// and a speech server that only hears, for dictating.

import { fileURLToPath } from "node:url";
import { WebSocketServer } from "ws";
import type { RoomPerson, Saying, SpeechState, Talk, TalkEnd, TalkStart } from "../voice-door.ts";

/** A talk the door was asked for: what it was given, and what came from him since. */
export type FakeTalk = {
	readonly start: TalkStart;
	/** Every call on it, by name and with what it was given; of the microphone only how many bytes came. */
	readonly calls: [name: keyof Talk, ...given: unknown[]][];
	heard: number;
	/** Its context has ended, or he closed it. */
	isOver: boolean;
};

/** Something the door was asked to read aloud. */
export type FakeSaying = Saying & { isStopped: boolean };

export type FakeVoice = {
	/** How far voice is set up. */
	state: SpeechState;
	/** Whether its door is there, and whether it can run a talk; `false`: an older version. */
	hasDoor: boolean;
	hasTalk: boolean;
	/** What the next talk begins with: itself, why it can't, nothing at all for now (`hangs`), or a fault. */
	begins: "talk" | TalkEnd | "hangs" | "throws";
	readonly talks: FakeTalk[];
	readonly sayings: FakeSaying[];
	/** What `watching` says: somebody talks or dictates in the page. */
	page: boolean;
	readonly changed: Set<() => void>;
	url: string;
	readonly rooms: { readonly room: string; readonly person: RoomPerson }[];
};

export const FAKE_VOICE = fileURLToPath(new URL("./fake-voice/", import.meta.url));

/** The stand-in's state, one for the process (the plugin's server facet reads the same). */
export const fakeVoice: FakeVoice = {
	state: "ready",
	hasDoor: true,
	hasTalk: true,
	begins: "talk",
	talks: [],
	sayings: [],
	page: false,
	changed: new Set(),
	url: "",
	rooms: [],
};
(globalThis as unknown as { fakeVoice: FakeVoice }).fakeVoice = fakeVoice;

/** The stand-in as it is at the start of a test. */
export function resetVoice(): void {
	Object.assign(fakeVoice, { state: "ready", hasDoor: true, hasTalk: true, begins: "talk", page: false });
	fakeVoice.talks.length = 0;
	fakeVoice.sayings.length = 0;
	fakeVoice.rooms.length = 0;
}

/** Somebody talks or dictates in the page of Pi, or no longer does. */
export function setPage(on: boolean): void {
	fakeVoice.page = on;
	for (const changed of [...fakeVoice.changed]) changed();
}

/** So many seconds of silence, as his voice. */
export const sound = (seconds: number): [rate: number, samples: Uint8Array] => [
	24_000,
	new Uint8Array(seconds * 24_000 * 2),
];

/** A speech server that hears somebody dictate, until it is closed. */
export async function speechServer() {
	resetVoice();
	const server = new WebSocketServer({ port: 0, host: "127.0.0.1" });
	await new Promise((resolve) => server.once("listening", resolve));
	fakeVoice.url = `ws://127.0.0.1:${(server.address() as { port: number }).port}`;
	const tell = (event: object) => {
		for (const socket of server.clients) socket.send(JSON.stringify(event));
	};
	server.on("connection", (socket) => socket.send(JSON.stringify({ type: "welcome" })));
	return {
		/** Somebody begins to speak, has said so much, and stops. */
		begins: () => tell({ type: "speech_start" }),
		says: (text: string) => tell({ type: "interim", text, ms: 1 }),
		ends: (text: string) => {
			tell({ type: "speech_end" });
			tell({ type: "final", text, ms: 1 });
		},
		open: () => server.clients.size,
		close: () => server.close(),
	};
}
