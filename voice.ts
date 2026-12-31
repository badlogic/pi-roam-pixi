// His voice: what he says, through a room of the Voice mode plugin (`voice-door.ts`), sentence by sentence, to his body on the machine.
// The room is there only while he talks and for a moment after. The body gets sound and nothing else: no address, no token.

import { type Ctx, reportWarning, type WorkspaceId } from "@earendil-works/pi-roam/v1";
import { SpeechChunker } from "./voice/speech-text.ts";
import type { DoorNow } from "./voice-door.ts";

/** Hears him; `play` is another piece at `rate` samples a second, `hush` ends it at once. */
export type Ears = { play(rate: number, samples: Uint8Array): void; hush(): void };

/** The longest he reads aloud of one text: as much as his bubble shows. */
const SPOKEN_MAX = 700;
/** How long an unused room stays. */
const LINGERS_MS = 60_000;
/** The room's binary frames that carry the agent's speech (the plugin's `voice/protocol.ts`). */
const AGENT_AUDIO = 1;

/** What the room says that matters here. */
type RoomEvent =
	| { readonly type: "tts_start"; readonly id: string; readonly sampleRate: number }
	| { readonly type: "tts_error" | "error"; readonly message: string }
	| { readonly type: "other" };

/** The voice of one creature that is out. */
export class Voice {
	readonly #door: DoorNow;
	readonly #workspace: WorkspaceId;
	readonly #person: { readonly id: string; readonly name: string };
	readonly #ears: Ears;
	#room: { readonly socket: WebSocket; readonly language: string } | undefined;
	/** The text he is saying now, by the start of its sentences' ids; what else comes in is dropped. */
	#saying: string | undefined;
	#rate = 0;
	#count = 0;
	#leaves: ReturnType<typeof setTimeout> | undefined;

	constructor(
		door: DoorNow,
		workspace: WorkspaceId,
		person: { readonly id: string; readonly name: string },
		ears: Ears,
	) {
		this.#door = door;
		this.#workspace = workspace;
		this.#person = person;
		this.#ears = ears;
	}

	/** Says `text`, an agent's Markdown, in place of what he was saying. Without speech here nothing happens. */
	async say(text: string, ctx: Ctx): Promise<void> {
		this.stop();
		const sentences = spokenOf(text);
		if (sentences.length === 0) return;
		const saying = `${Date.now().toString(36)}x${++this.#count}`;
		this.#saying = saying;
		const room = await this.#enter(languageOf(text), ctx);
		// Stopped, or told something else, while the room opened.
		if (room === undefined || this.#saying !== saying) return;
		for (const [index, sentence] of sentences.entries())
			room.send(JSON.stringify({ type: "speak", id: `${saying}-${index}`, text: sentence }));
		this.#linger();
	}

	/** Quiet, at once. */
	stop(): void {
		if (this.#saying === undefined) return;
		this.#saying = undefined;
		this.#ears.hush();
		if (this.#room?.socket.readyState === WebSocket.OPEN) this.#room.socket.send(JSON.stringify({ type: "cancel" }));
	}

	close(): void {
		clearTimeout(this.#leaves);
		this.#saying = undefined;
		this.#room?.socket.close();
		this.#room = undefined;
	}

	#linger(): void {
		clearTimeout(this.#leaves);
		this.#leaves = setTimeout(() => this.close(), LINGERS_MS);
		this.#leaves.unref();
	}

	/** The room, open; another one for another language, which it is told only at its start. */
	async #enter(language: string, ctx: Ctx): Promise<WebSocket | undefined> {
		if (this.#room?.language === language && this.#room.socket.readyState === WebSocket.OPEN)
			return this.#room.socket;
		this.#room?.socket.close();
		this.#room = undefined;
		const door = this.#door();
		const speech = await door?.at(this.#workspace, ctx);
		if (door === undefined || speech === undefined) return undefined;
		const name = `p2-pixi-${this.#workspace.replace(/[^A-Za-z0-9_-]/g, "").slice(0, 140)}`;
		const socket = await door.room(speech, name, { ...this.#person, language }, ctx);
		if (socket === undefined) return undefined;
		socket.binaryType = "arraybuffer";
		socket.addEventListener("message", ({ data }) => this.#hear(data));
		socket.addEventListener("close", () => {
			if (this.#room?.socket === socket) this.#room = undefined;
		});
		this.#room = { socket, language };
		if (socket.readyState === WebSocket.OPEN) return socket;
		return new Promise((resolve) => {
			socket.addEventListener("open", () => resolve(socket), { once: true });
			for (const end of ["close", "error"] as const)
				socket.addEventListener(end, () => resolve(undefined), { once: true });
		});
	}

	#hear(data: string | ArrayBuffer): void {
		if (typeof data === "string") {
			// The plugin's own server speaks its protocol.
			const event = JSON.parse(data) as RoomEvent;
			if (event.type === "tts_start") this.#rate = event.sampleRate;
			else if (event.type === "tts_error" || event.type === "error") console.warn(`pixi: speech: ${event.message}`);
			return;
		}
		const sound = soundOf(data);
		// The last of what was cut off may still come.
		if (
			sound === undefined ||
			this.#rate === 0 ||
			this.#saying === undefined ||
			!sound.id.startsWith(`${this.#saying}-`)
		)
			return;
		this.#linger();
		this.#ears.play(this.#rate, sound.samples);
	}
}

/** What a binary frame of the room carries of the agent's speech: which sentence's, and its samples. */
export function soundOf(data: ArrayBuffer): { readonly id: string; readonly samples: Uint8Array } | undefined {
	const frame = new Uint8Array(data);
	const [kind, length] = frame;
	if (kind !== AGENT_AUDIO || length === undefined) return undefined;
	const id = String.fromCharCode(...frame.subarray(2, 2 + length));
	return { id, samples: frame.subarray(2 + length + (length & 1)) };
}

/** Says why he said nothing, where that is a fault; that he can't speak here is none. */
export function reportSilence(error: unknown, ctx: Ctx): void {
	if (ctx.abortSignal?.aborted !== true) reportWarning(`pixi: he could not say it aloud: ${String(error)}`, ctx);
}

/** The sentences of `text` to say aloud: no code, no tables, "a link" for an address, no more than his bubble shows. */
export function spokenOf(text: string): string[] {
	const out: string[] = [];
	let length = 0;
	for (const sentence of new SpeechChunker().push(text, true)) {
		length += sentence.length + 1;
		if (length > SPOKEN_MAX && out.length > 0) break;
		out.push(sentence.slice(0, SPOKEN_MAX));
	}
	return out;
}

const GERMAN =
	/\b(?:der|die|das|und|ist|nicht|ein|eine|ich|du|wir|sie|es|mit|für|auf|dass|auch|noch|nur|von|zu|im|dem|den)\b|[äöüß]/giu;
const ENGLISH = /\b(?:the|and|is|not|an|you|we|they|it|with|for|on|that|also|only|of|to|in|are|was|this|have)\b/giu;

/** The language to say `text` in: German where it is surely that, else English. */
export function languageOf(text: string): "de" | "en" {
	const count = (words: RegExp) => text.match(words)?.length ?? 0;
	return count(GERMAN) > count(ENGLISH) ? "de" : "en";
}
