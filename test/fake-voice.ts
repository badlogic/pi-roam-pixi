// What the tests say for the Voice mode plugin's stand-in (`fake-voice/`), and the speech server behind it: it "says" a sentence as
// a second of silence, in pieces, and notes what it was asked.

import { fileURLToPath } from "node:url";
import { WebSocketServer } from "ws";
import type { RoomPerson, SpeechState } from "../voice-door.ts";

export type FakeVoice = {
	/** How far voice is set up. */
	state: SpeechState;
	url: string;
	/** Whether its door has `watching`, as from 0.4.1 on, and what that says. */
	watches: boolean;
	page: boolean;
	/** What its door's `speaking` does, as from 0.4.2 on; `missing`: not there, as before. */
	speaking: "missing" | "holds" | "refuses" | "hangs";
	/** Whom it holds now, and everybody it was ever asked for. */
	readonly held: Set<object>;
	readonly asked: object[];
	readonly changed: Set<() => void>;
	readonly rooms: { readonly room: string; readonly person: RoomPerson }[];
};

export const FAKE_VOICE = fileURLToPath(new URL("./fake-voice/", import.meta.url));
const RATE = 24_000;

/** The stand-in's state, one for the process (the plugin's server facet reads the same). */
export const fakeVoice: FakeVoice = {
	state: "ready",
	url: "",
	watches: false,
	page: false,
	speaking: "missing",
	held: new Set(),
	asked: [],
	changed: new Set(),
	rooms: [],
};
(globalThis as unknown as { fakeVoice: FakeVoice }).fakeVoice = fakeVoice;

/** A speech server until it is closed: the sentences asked for, and how often it was told to stop. */
export async function speechServer(version: "0.4.0" | "0.4.1" | "0.4.2" = "0.4.2") {
	const server = new WebSocketServer({ port: 0, host: "127.0.0.1" });
	await new Promise((resolve) => server.once("listening", resolve));
	fakeVoice.url = `ws://127.0.0.1:${(server.address() as { port: number }).port}`;
	fakeVoice.state = "ready";
	fakeVoice.rooms.length = 0;
	fakeVoice.watches = version !== "0.4.0";
	fakeVoice.page = false;
	fakeVoice.speaking = version === "0.4.2" ? "holds" : "missing";
	fakeVoice.held.clear();
	fakeVoice.asked.length = 0;
	const said: string[] = [];
	let shared = 1;
	const tell = (event: object) => {
		for (const socket of server.clients) socket.send(JSON.stringify(event));
	};
	const heard = {
		said,
		cancels: 0,
		/** Bytes of the microphone so far. */
		listened: 0,
		/** Somebody begins to speak, has said so much, and stops. */
		begins: () => tell({ type: "speech_start" }),
		says: (text: string) => tell({ type: "interim", text, ms: 1 }),
		ends: (text: string) => {
			tell({ type: "speech_end" });
			tell({ type: "final", text, ms: 1 });
		},
		/** Somebody talks or dictates in the page, as the door says it. */
		watch: (on: boolean) => {
			fakeVoice.page = on;
			for (const changed of [...fakeVoice.changed]) changed();
		},
		/** So many of the person are in the room; 2: the page of Pi, too. */
		share: (connections: number) => {
			shared = connections;
			tell({ type: "member_updated", member: { id: fakeVoice.rooms.at(-1)?.person.id, connections } });
		},
		open: () => server.clients.size,
		close: () => server.close(),
	};
	server.on("connection", (socket) => {
		socket.send(
			JSON.stringify({ type: "welcome", you: { id: fakeVoice.rooms.at(-1)?.person.id, connections: shared } }),
		);
		socket.on("message", (data, isBinary) => {
			if (isBinary) {
				heard.listened += data.length;
				return;
			}
			const command = JSON.parse(String(data)) as { type: string; id: string; text: string };
			if (command.type === "cancel") heard.cancels++;
			if (command.type !== "speak") return;
			said.push(command.text);
			socket.send(JSON.stringify({ type: "tts_start", id: command.id, voice: "a voice", sampleRate: RATE }));
			const { length } = command.id;
			const head = Buffer.from([1, length, ...Buffer.from(command.id, "ascii"), ...(length % 2 === 1 ? [0] : [])]);
			for (let i = 0; i < 10; i++) socket.send(Buffer.concat([head, Buffer.alloc((RATE / 10) * 2)]));
			socket.send(JSON.stringify({ type: "tts_done", id: command.id, cancelled: false }));
		});
	});
	return heard;
}
