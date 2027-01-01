// His body's protocol as the plugin speaks it (`docs/protocol.md`; the body's side is `body/src/wire.rs`).

import { arr, num, obj, oneOf, opt, type Static, str, union } from "@earendil-works/pi-roam/v1";

/** The protocol's version, in a body's first message. */
export const PROTOCOL = 1;

/** The kinds of frames. `hand` is what a person would do, for the stand-in without a desktop alone. */
export const KIND = { hello: 1, request: 2, answer: 3, failure: 4, event: 5, voice: 6, heard: 7, hand: 9 } as const;

/** The most a frame says it carries. */
const FRAME_MAX = 1 << 20;

/** The bytes before a frame's body: its length, its kind and its id. */
const HEAD = 9;

/** One frame. */
export type Frame = { readonly kind: number; readonly id: number; readonly body: unknown };

/** `body` as the frame that carries it: JSON, or sound as it is. */
export function encode(kind: number, id: number, body: object | Uint8Array): Uint8Array {
	const text = body instanceof Uint8Array ? body : new TextEncoder().encode(JSON.stringify(body));
	const out = new Uint8Array(HEAD + text.length);
	const view = new DataView(out.buffer);
	view.setUint32(0, text.length + HEAD - 4, true);
	out[4] = kind;
	view.setUint32(5, id, true);
	out.set(text, HEAD);
	return out;
}

/** Puts a stream of bytes, chunked anyhow, back together into frames. */
export class Decoder {
	readonly #take: (frame: Frame) => void;
	#left = Buffer.alloc(0);

	constructor(take: (frame: Frame) => void) {
		this.#take = take;
	}

	/** Takes the next bytes. Throws when they break the protocol: the stream can't be read any further. */
	push(chunk: Uint8Array): void {
		this.#left = Buffer.concat([this.#left, chunk]);
		while (this.#left.length >= 4) {
			const length = this.#left.readUInt32LE(0);
			if (length < HEAD - 4 || length > FRAME_MAX) throw new Error(`a frame of ${length} bytes`);
			if (this.#left.length < length + 4) return;
			const frame = this.#left.subarray(0, length + 4);
			this.#left = this.#left.subarray(length + 4);
			const kind = frame[4]!;
			const body =
				kind === KIND.heard ? new Uint8Array(frame.subarray(HEAD)) : JSON.parse(frame.toString("utf8", HEAD));
			this.#take({ kind, id: frame.readUInt32LE(5), body });
		}
	}
}

/** The moods he shows. */
export const Mood = oneOf("calm", "happy", "sad", "angry", "love", "surprised", "sleepy");

/** A window he sees. */
export const DeskWindow = obj({ window: num(), app: str(), title: str(), frame: arr(num()) });

/** A window he sees (see `DeskWindow`). */
export type DeskWindow = Static<typeof DeskWindow>;

/** The window he was set down on, whose program it is, and where in the window he was let go. */
export type DroppedOn = DeskWindow & { readonly pid: number; readonly at: readonly [number, number] };

/** What a body tells by itself. A program of ours wrote it, checked for its hash before it was started. */
export type BodyEvent =
	/** `hushed`: somebody stopped what he said aloud, or nobody can hear him now. */
	| { readonly event: "clicked" | "thrown" | "hushed" }
	/** Somebody used the buttons of his bubble, or it ended as nobody can see him: how talking and dictating stand now. */
	| {
			readonly event: "talk";
			readonly mode: "write" | "talk" | "dictate";
			readonly mic: boolean;
			readonly voice: boolean;
	  }
	/** Somebody stopped what he does on the side. */
	| { readonly event: "stopped"; readonly id: string }
	/** What became of the microphone. */
	| { readonly event: "mic"; readonly is: "closed" | "asks" | "open" | "denied" | "missing" }
	| { readonly event: "said"; readonly text: string }
	| {
			readonly event: "answered";
			readonly ask: string;
			readonly button?: string;
			readonly text?: string;
			readonly closed?: true;
	  }
	/** Somebody set him down on a window and left him there. */
	| { readonly event: "dropped"; readonly window: DroppedOn };

/** The longest words he shows. */
export const TEXT_MAX = 2000;

/** What an agent may ask of him (`docs/protocol.md`, "Requests"); the plugin adds what is its own. */
export const Command = union([
	obj({ do: oneOf("look") }),
	obj({ do: oneOf("say"), text: str({ min: 1, max: TEXT_MAX }) }),
	obj({
		do: oneOf("ask"),
		text: str({ min: 1, max: TEXT_MAX }),
		buttons: arr(str({ min: 1, max: 60 }), { max: 5 }),
	}),
	obj({ do: oneOf("go"), window: str({ min: 1, max: 300 }) }),
	obj({ do: oneOf("mood"), mood: Mood, seconds: opt(num({ min: 1, max: 600 })) }),
]);

/** What an agent may ask of him (see `Command`). */
export type Command = Static<typeof Command>;
