// Dictating into the field of his bubble: what the microphone hears goes to a room of the Voice mode plugin and comes back as words for
// the field. Nothing is sent, nothing is read aloud and no run is stopped; Return or the send button does the rest.

/** What goes on, for his face and his light. */
export type Hearing = "listening" | "hearing";

/** What a dictation needs around it. */
export type DictationDeps = {
	/** The room, open; its end ends the dictation. */
	readonly socket: WebSocket;
	/** Words for the field, in place of the last that weren't `done`. */
	dictated(text: string, done: boolean): void;
	shows(phase: Hearing): void;
	ended(): void;
};

type RoomEvent = { readonly type: string; readonly text?: string };

/** One dictation, from its start to `close`. */
export class Dictation {
	readonly #deps: DictationDeps;
	#isOver = false;

	constructor(deps: DictationDeps) {
		this.#deps = deps;
		deps.socket.addEventListener("message", ({ data }) => {
			// The plugin's own server speaks its protocol.
			if (typeof data === "string" && !this.#isOver) this.#onRoom(JSON.parse(data) as RoomEvent);
		});
		deps.socket.addEventListener("close", () => {
			if (!this.#isOver) deps.ended();
		});
		deps.shows("listening");
	}

	/** What the microphone hears: 16 kHz, 16 bit, one channel. */
	hear(samples: Uint8Array): void {
		if (this.#deps.socket.readyState === WebSocket.OPEN) this.#deps.socket.send(samples.slice());
	}

	/** The microphone was closed: what was understood so far stays. */
	deaf(): void {
		if (this.#deps.socket.readyState === WebSocket.OPEN) this.#deps.socket.send(JSON.stringify({ type: "reset" }));
		this.#deps.shows("listening");
	}

	close(): void {
		this.#isOver = true;
		this.#deps.socket.close();
	}

	#onRoom({ type, text = "" }: RoomEvent): void {
		if (type === "speech_start") this.#deps.shows("hearing");
		else if (type === "speech_end") this.#deps.shows("listening");
		else if (type === "interim" || type === "final") this.#deps.dictated(text, type === "final");
	}
}
