// A conversation by voice between whoever sits at the computer and the session's agent, while it is turned on: what the microphone
// hears goes to a room of the Voice mode plugin and comes back as words; those are messages to the session; its answers are read
// aloud sentence by sentence while they are written. Real words over his speech cut it and stop the run, noise and his own echo
// don't, "stop" stops (`voice/interruption.ts`). The body only hears and plays; the system there takes his own voice out of what
// the microphone hears. The page's engine of that plugin (`voice/engine.ts`) is the model; what it does for a browser is left out.

import type { ConversationView } from "@earendil-works/pi-roam/v1/web";
import { Record } from "./record.ts";
import { responses } from "./voice/answers.ts";
import { ECHO_TAIL_MS, Interruption, type Sounded } from "./voice/interruption.ts";
import { inOneGo, isStopCommand, SpeechChunker } from "./voice/speech-text.ts";
import { PendingTranscripts } from "./voice/transcripts.ts";
import { type Ears, languageOf, soundOf } from "./voice.ts";

/** What he is at in the conversation, for his face and his tab. */
export type Phase = "listening" | "hearing" | "thinking" | "speaking";

/** What a conversation needs around it. */
export type TalkDeps = {
	/** The room, open; its end ends the conversation. */
	readonly socket: WebSocket;
	readonly ears: Ears;
	send(text: string, requestId: string): Promise<unknown>;
	stop(): Promise<{ readonly restored: readonly string[] }>;
	/** Another phase. */
	shows(phase: Phase): void;
	/** What the person said, as it is understood so far, and his answer as far as it is written; `thinks`: it is on its way. */
	exchange(mine: string, text: string, thinks: boolean): void;
	/** The session, for the log. */
	readonly name: string;
	ended(why: string): void;
	log(message: string): void;
};

/** The largest piece of the microphone the room takes at once. */
const PIECE = 16_000;
/** How many sentences wait in the room; the others wait here, as it refuses more than it can say. */
const MOST_IN_ROOM = 8;
/** What he said lately is remembered for telling his echo from somebody's words. */
const REMEMBERS = 40;

type RoomEvent = {
	readonly type: string;
	readonly id?: string;
	readonly text?: string;
	readonly sampleRate?: number;
	readonly unfinished?: boolean;
	readonly silence?: number;
	readonly message?: string;
};

/** One to be said, of `answer`. */
type Sentence = { readonly id: string; readonly answer: string; readonly text: string };

/** What of `one` was heard by `now`, when it was cut: its words as far as its sound was played. */
function heardUntil<One extends Sounded>(one: One, now: number): One {
	const to = one.to ?? now;
	if (to <= now) return one;
	const share = (now - one.from) / (to - one.from);
	const length = Math.ceil(one.text.length * share);
	// A word begun counts.
	const [rest] = /^[\p{L}\p{N}'’-]*/u.exec(one.text.slice(length))!;
	return { ...one, text: one.text.slice(0, length) + rest, to: now };
}

/** One conversation, from its start to `close`. */
export class Talk {
	readonly #deps: TalkDeps;
	/** Answers up to this entry, and the one written when it began, are not read. */
	#baseline: { readonly entry: number; readonly live: string | undefined } | undefined;
	readonly #chunkers = new Map<string, SpeechChunker>();
	/** Answers no longer read: finished, or talked over. */
	readonly #done = new Set<string>();
	#answers: readonly string[] = [];
	/** The answers there are, by key. */
	#keys: readonly string[] = [];
	readonly #waiting: Sentence[] = [];
	readonly #inRoom = new Map<string, string>();
	/** What was said, and from when until when. */
	#sounded: (Sounded & { readonly id: string })[] = [];
	/** Until when what was sent to be played is heard. */
	#playsUntil = 0;
	#rate = 0;
	#count = 0;
	#language = "";
	#isBusy = false;
	#isHearing = false;
	/** Muted, he writes only: nothing is asked of the room. */
	#isMute = false;
	/** What was said last, as it was understood. */
	#heard = "";
	/** What is being said, not understood for good. */
	#hearing = "";
	/** Seconds since the last word when it was understood. */
	#silence = 0;
	/** The last entry when somebody spoke last: what came after is the answer. */
	#asked = -1;
	#shown: Phase | undefined;
	/** The exchange as it was last told. */
	#told = "";
	#view: ConversationView | undefined;
	#record: Record | undefined;
	#timer: ReturnType<typeof setTimeout> | undefined;
	#isOver = false;
	readonly #interruption: Interruption;
	readonly #transcripts: PendingTranscripts;

	constructor(deps: TalkDeps) {
		this.#deps = deps;
		this.#interruption = new Interruption({
			state: () => ({
				busy: this.#isBusy,
				speaking: this.#speaks(),
				echoing: Date.now() < this.#playsUntil + ECHO_TAIL_MS,
				chatMode: false,
				agentName: undefined,
				said: () => [...this.#answers, ...this.#sounded.map(({ text }) => text)],
				sounded: () => this.#sounded,
			}),
			cutSpeech: () => this.cut("words over his"),
			stopRun: () => this.#transcripts.stopping(deps.stop()),
			dropStream: () => {},
			release: ({ text, stopped }) => this.#deliver(text, stopped),
			log: deps.log,
		});
		this.#transcripts = new PendingTranscripts({
			target: () =>
				this.#isOver
					? undefined
					: {
							send: async (text, requestId) => {
								await deps.send(text, requestId);
								this.#record?.mark("arrived");
							},
							stop: () => deps.stop(),
						},
			busy: () => this.#isBusy,
			log: deps.log,
			onError: deps.log,
			onChange: () => {},
		});
		deps.socket.addEventListener("message", ({ data }) => this.#onRoom(data));
		deps.socket.addEventListener("close", () => this.#end("the speech service went away"));
	}

	/** Follows the session's answers; `view` is another one's value from now on. */
	follow(view: unknown): void {
		this.#onView(view as ConversationView | null);
	}

	/** What the microphone hears: 16 kHz, 16 bit, one channel. */
	hear(samples: Uint8Array): void {
		if (this.#isOver || this.#deps.socket.readyState !== WebSocket.OPEN) return;
		for (let at = 0; at < samples.length; at += PIECE) this.#deps.socket.send(samples.slice(at, at + PIECE));
	}

	/** The microphone was closed: what was begun is no longer said. */
	deaf(): void {
		const held = this.#interruption.reset();
		this.#isHearing = false;
		if (held.text !== undefined) this.#deliver(held.text, held.stopped);
		this.#send({ type: "reset" });
		this.#show();
	}

	/** Whether he says his answers aloud, or only writes them; muted in the middle of a sentence, it ends there. */
	mute(on: boolean): void {
		this.#isMute = on;
		if (on) this.cut("muted");
	}

	/** The person wrote `text` instead of saying it: its answer is read, too. */
	typed(text: string): void {
		this.#hearing = "";
		this.#heard = text;
		this.#asked = this.#last();
	}

	/** Says something besides his answers, after what he is saying. */
	say(sentences: readonly string[]): void {
		// A room says an id once, also when the talk before this one asked for it.
		const answer = `say${Date.now().toString(36)}x${++this.#count}`;
		this.#ask(sentences.map((text, index) => ({ id: `${answer}-${index}`, answer, text })));
	}

	/** Stops what he says; the answers known so far are not read any further. */
	cut(why: string): void {
		// Also what is written just now and not yet a whole sentence.
		for (const key of this.#keys) this.#done.add(key);
		this.#chunkers.clear();
		if (!this.#speaks()) return;
		this.#record?.tell(`not heard, cut: ${why}`, this.#view);
		this.#deps.log(`speech cut: ${why}`);
		this.#waiting.length = 0;
		this.#inRoom.clear();
		const now = Date.now();
		this.#sounded = this.#sounded.filter(({ from }) => from < now).map((one) => heardUntil(one, now));
		this.#playsUntil = now;
		this.#send({ type: "cancel" });
		this.#deps.ears.hush();
		this.#show();
	}

	close(): void {
		if (this.#isOver) return;
		this.#isOver = true;
		clearTimeout(this.#timer);
		this.#interruption.reset();
		this.#transcripts.clear();
		this.#deps.ears.hush();
		this.#deps.socket.close();
	}

	#end(why: string): void {
		if (this.#isOver) return;
		this.close();
		this.#deps.ended(why);
	}

	#speaks(): boolean {
		return this.#waiting.length > 0 || this.#inRoom.size > 0 || Date.now() < this.#playsUntil;
	}

	#send(command: object): void {
		if (this.#deps.socket.readyState === WebSocket.OPEN) this.#deps.socket.send(JSON.stringify(command));
	}

	#onRoom(data: string | ArrayBuffer): void {
		if (this.#isOver) return;
		if (typeof data !== "string") {
			const sound = soundOf(data);
			const text = sound && this.#inRoom.get(sound.id);
			// The last of what was cut off may still come.
			if (sound === undefined || text === undefined || this.#rate === 0) return;
			const from = Math.max(this.#playsUntil, Date.now());
			this.#playsUntil = from + (sound.samples.length / 2 / this.#rate) * 1000;
			const last = this.#sounded.at(-1);
			if (last?.id === sound.id) this.#sounded[this.#sounded.length - 1] = { ...last, to: this.#playsUntil };
			else this.#sounded = [...this.#sounded, { id: sound.id, text, from, to: this.#playsUntil }].slice(-REMEMBERS);
			this.#deps.ears.play(this.#rate, sound.samples);
			this.#record?.mark("sound");
			this.#record?.tell("heard", this.#view);
			this.#show();
			return;
		}
		// The plugin's own server speaks its protocol.
		const event = JSON.parse(data) as RoomEvent;
		switch (event.type) {
			case "tts_start":
				this.#rate = event.sampleRate ?? 0;
				return;
			case "tts_done":
			case "tts_error":
				if (event.type === "tts_error") this.#deps.log(`speech failed: ${event.message}`);
				this.#inRoom.delete(event.id ?? "");
				this.#fill();
				break;
			case "speech_start":
				this.#isHearing = true;
				this.#interruption.speechStart();
				break;
			case "speech_end":
				this.#isHearing = false;
				this.#fill();
				break;
			case "interim":
				this.#interruption.interim(event.text ?? "");
				// Over his speech it may be his own voice coming back.
				if (!this.#speaks() && event.text) this.#hears(event.text);
				break;
			case "final": {
				const { text, stopped } = this.#interruption.final(
					(event.text ?? "").trim(),
					event.unfinished,
					event.silence,
				);
				this.#silence = event.silence ?? 0;
				if (text !== undefined) this.#deliver(text, stopped);
				else this.#tell();
				break;
			}
			case "error":
				this.#deps.log(`room: ${event.message}`);
				if (event.id !== undefined) this.#inRoom.delete(event.id);
				break;
			default:
				return;
		}
		this.#show();
	}

	/** The last entry there is. */
	#last(): number {
		return this.#view?.entries.reduce((most, { id }) => Math.max(most, id), -1) ?? -1;
	}

	/** Words of somebody's: "stop", or a message. */
	#deliver(text: string, stopped: boolean): void {
		this.#hearing = "";
		if (isStopCommand(text) && (stopped || this.#isBusy || this.#speaks())) {
			this.cut("stop");
			if (this.#isBusy) void this.#deps.stop().catch((error) => this.#deps.log(`stop failed: ${String(error)}`));
			return;
		}
		this.cut("a new message");
		this.#record?.tell("not heard, another word came", this.#view);
		this.#heard = text;
		this.#asked = this.#last();
		this.#record = new Record(this.#deps.name, this.#silence, this.#asked);
		this.#tell();
		this.#transcripts.push(text, !stopped);
	}

	#onView(view: ConversationView | null): void {
		if (view === null || this.#isOver) return;
		this.#view = view;
		this.#record?.look(view);
		const answers = responses(view);
		this.#isBusy = Boolean((view.docs["pi.live"] as { readonly run?: unknown } | undefined)?.run);
		this.#baseline ??= {
			entry: view.entries.reduce((most, { id }) => Math.max(most, id), -1),
			live: answers.find(({ done }) => !done)?.key,
		};
		const { entry: before, live } = this.#baseline;
		const mine = answers.filter(({ key, entry }) => key !== live && (entry === undefined || entry > before));
		this.#keys = mine.map(({ key }) => key);
		this.#answers = mine.slice(-3).map(({ text }) => text);
		for (const { key, text, done, closed } of mine) {
			if (this.#done.has(key)) continue;
			let chunker = this.#chunkers.get(key);
			if (chunker === undefined) {
				chunker = new SpeechChunker();
				this.#chunkers.set(key, chunker);
			}
			const ready = chunker.push(text, done || closed);
			this.#ask(ready.map((sentence) => ({ id: `${key}-${++this.#count}`, answer: key, text: sentence })));
			if (done) {
				this.#done.add(key);
				this.#chunkers.delete(key);
			}
		}
		this.#tell();
		this.#show();
	}

	/** Somebody is saying something new: it stands in the bubble at once. */
	#hears(text: string): void {
		this.#hearing = text;
		this.#tell();
	}

	/** Tells the exchange when it is another. */
	#tell(): void {
		if (this.#isOver) return;
		const isNew = this.#hearing !== "";
		const mine = isNew ? this.#hearing : this.#heard;
		const view = this.#view;
		const answers =
			isNew || view === undefined
				? []
				: responses(view).filter(
						({ key, entry }) => key !== this.#baseline?.live && (entry === undefined || entry > this.#asked),
					);
		const text = answers.findLast((answer) => answer.text.trim() !== "")?.text ?? "";
		const thinks =
			!isNew &&
			mine !== "" &&
			text === "" &&
			(this.#isBusy || this.#transcripts.size > 0 || this.#record?.isOpen === true);
		const now = `${thinks}\n${mine}\n${text}`;
		if (now === this.#told || (mine === "" && text === "")) return;
		this.#told = now;
		this.#deps.exchange(mine, text, thinks);
	}

	/** Has the room say `sentences`, which are there together. */
	#ask(sentences: readonly Sentence[]): void {
		if (sentences.length === 0) return;
		this.#record?.mark("sentence");
		if (this.#isMute) this.#record?.tell("he is muted", this.#view);
		if (this.#isMute || this.#isOver) return;
		this.#waiting.push(...sentences);
		this.#fill();
	}

	#fill(): void {
		// Nothing is said into what somebody is just saying; the next word of theirs decides what becomes of it.
		while (!this.#isHearing && this.#inRoom.size < MOST_IN_ROOM) {
			const [next] = this.#waiting;
			if (next === undefined) return;
			// While nothing is said, what is there of an answer goes as one text, under the first sentence's id: said alone, the first
			// would sound unlike the rest. Later ones the room puts together itself.
			const other = this.#waiting.findIndex(({ answer }) => answer !== next.answer);
			const ready = this.#waiting.slice(0, this.#inRoom.size > 0 ? 1 : other < 0 ? undefined : other);
			const { count, text } = inOneGo(ready.map((one) => one.text));
			this.#waiting.splice(0, count);
			const language = languageOf(text);
			if (language !== this.#language) this.#send({ type: "config", language });
			this.#language = language;
			this.#inRoom.set(next.id, text);
			this.#send({ type: "speak", id: next.id, text });
		}
	}

	#show(): void {
		if (this.#isOver) return;
		clearTimeout(this.#timer);
		const phase: Phase = this.#isHearing
			? "hearing"
			: this.#speaks()
				? "speaking"
				: this.#isBusy
					? "thinking"
					: "listening";
		// Nobody says when the last sound was heard: it is known from how long it is.
		if (phase === "speaking" && this.#inRoom.size === 0 && this.#waiting.length === 0)
			this.#timer = setTimeout(() => this.#show(), Math.max(20, this.#playsUntil - Date.now() + 20));
		if (phase === this.#shown) return;
		this.#shown = phase;
		this.#deps.shows(phase);
	}
}
