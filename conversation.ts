// Talking with whoever sits at the computer (`talk.ts`), or taking down what they dictate (`dictation.ts`): from the button in his
// bubble until it is pressed again, nobody can see him, the page of Pi takes the conversation over, or something is missing. His
// bubble may be closed meanwhile. It is off until somebody turns it on, and never comes back by itself.

import {
	type Ctx,
	type PersonId,
	type PiRoamPrincipal,
	reportWarning,
	type SessionId,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import type { ConversationKey } from "@earendil-works/pi-roam/v1/harness";
import { AgentConversation } from "@earendil-works/pi-roam/v1/sessions";
import { Dictation } from "./dictation.ts";
import { untilMayNot } from "./may-send.ts";
import { enter, type Whose } from "./room.ts";
import { type Phase, Talk } from "./talk.ts";
import { type Ears, spokenOf } from "./voice.ts";
import type { DoorNow } from "./voice-door.ts";
import { type Part, speakAs } from "./voice-mode.ts";

/** What is on: nothing (`write`), a talk or a dictation; whether the microphone is open and he is heard. */
export type Switches = {
	readonly mode: "write" | "talk" | "dictate";
	readonly mic: boolean;
	readonly voice: boolean;
};
export const OFF: Switches = { mode: "write", mic: false, voice: false };

/** Why it ended, where nobody ended it. */
export type Ended = "page" | "missing" | "gone" | "denied" | "microphone" | "mayNot" | "failed";

export type ConversationDeps = {
	readonly door: DoorNow;
	readonly whose: Whose;
	readonly session: SessionId;
	readonly ears: Ears;
	/** Tells his body how the switches stand, and what goes on. */
	sets(now: Switches): void;
	shows(phase: Phase): void;
	/** What stands in his bubble now (`TalkDeps.exchange`), and words for its field. */
	exchange(mine: string, text: string, thinks: boolean): void;
	dictated(text: string, done: boolean): void;
	/** A message to the session, in the words somebody said. */
	send(text: string, requestId: string): Promise<unknown>;
	stop(): Promise<unknown>;
	/** Runs what goes on beside a talk and ends with it. */
	readonly part: Part;
	/** It ended by itself. */
	ended(why: Ended): void;
};

/** The one conversation of a creature that is out. */
export class Conversation {
	readonly #deps: ConversationDeps;
	/** Each start another: what comes late from an old one is dropped. */
	#round = 0;
	#switches = OFF;
	#talk: Talk | Dictation | undefined;
	#stopView: (() => void) | undefined;
	/** Ends what the agent is told of the talk. */
	#stopSpeaking: AbortController | undefined;

	constructor(deps: ConversationDeps) {
		this.#deps = deps;
	}

	get mode(): Switches["mode"] {
		return this.#switches.mode;
	}

	/** Whether his answers are heard now, as they are written. */
	get isAloud(): boolean {
		return this.mode === "talk" && this.#switches.voice;
	}

	/** Has the switches stand as `next`; `isHis`: his body has done so already. */
	set(next: Switches, isHis: boolean, ctx: Ctx<PiRoamPrincipal>): void {
		const before = this.#switches;
		this.#switches = next.mode === "write" ? OFF : next;
		if (!isHis) this.#deps.sets(this.#switches);
		if (before.mode === next.mode) {
			if (this.#talk instanceof Talk && before.voice !== next.voice) this.#talk.mute(!next.voice);
			if (before.mic && !next.mic) this.#talk?.deaf();
			return;
		}
		this.#close();
		if (next.mode === "write") return;
		const round = ++this.#round;
		void this.#start(round, ctx).catch((error) => {
			if (round !== this.#round || ctx.abortSignal?.aborted === true) return;
			reportWarning(`pixi: the conversation did not start: ${String(error)}`, ctx);
			this.#end("failed");
		});
	}

	/** What the microphone hears. */
	hear(samples: Uint8Array): void {
		if (this.#switches.mic) this.#talk?.hear(samples);
	}

	/** What became of the microphone. */
	mic(is: string): void {
		if (this.mode === "write") return;
		if (is === "denied") this.#end("denied");
		else if (is === "missing") this.#end("microphone");
	}

	/** Says `text`, an agent's Markdown, besides his answers. */
	say(text: string): void {
		if (this.#talk instanceof Talk) this.#talk.say(spokenOf(text));
	}

	/** The person wrote instead of speaking. */
	typed(text: string): void {
		if (this.#talk instanceof Talk) this.#talk.typed(text);
	}

	/** What he says stops; the conversation goes on. */
	cut(why: string): void {
		if (this.#talk instanceof Talk) this.#talk.cut(why);
	}

	/** His body is gone. */
	close(): void {
		this.#switches = OFF;
		this.#close();
	}

	#close(): void {
		this.#round++;
		this.#stopSpeaking?.abort();
		this.#stopSpeaking = undefined;
		this.#stopView?.();
		this.#stopView = undefined;
		this.#talk?.close();
		this.#talk = undefined;
	}

	#end(why: Ended): void {
		this.close();
		this.#deps.sets(OFF);
		this.#deps.ended(why);
	}

	async #start(round: number, ctx: Ctx<PiRoamPrincipal>): Promise<void> {
		const { whose, session, door, ears, part } = this.#deps;
		const isOver = () => round !== this.#round;
		const room = await enter(door, whose, "en", () => !isOver() && this.#end("page"), ctx);
		if (isOver()) {
			if (room instanceof WebSocket) room.close();
			return;
		}
		if (room === undefined) return this.#end("missing");
		if (room === "page") return this.#end("page");
		const ended = () => !isOver() && this.#end("gone");
		if (this.mode === "dictate") {
			const { dictated, shows } = this.#deps;
			this.#talk = new Dictation({ socket: room, dictated, shows, ended });
			return;
		}
		const speaking = new AbortController();
		this.#stopSpeaking = speaking;
		const conversation = whose.conversation as ConversationKey;
		const person = whose.person as PersonId;
		void part(async (own) => {
			await untilMayNot(whose.workspace, person, own);
			if (!isOver()) this.#end("mayNot");
		}, speaking.signal).catch((error) => {
			if (!speaking.signal.aborted)
				reportWarning(`pixi: who may send to ${session} can't be followed: ${String(error)}`, ctx);
		});
		await speakAs(door(), { session, conversation, person }, part, speaking.signal, ctx);
		if (isOver()) return room.close();
		const feed = await ctx.get(AgentConversation, { session, conversation });
		const view = withTicks(feed, "read")?.view;
		if (view === undefined) throw new Error("the conversation can't be read");
		const watch = await view.watch(ctx);
		if (isOver()) {
			void watch.stop();
			return room.close();
		}
		const talk = new Talk({
			socket: room,
			ears,
			send: this.#deps.send,
			stop: async () => {
				await this.#deps.stop();
				return { restored: [] };
			},
			shows: this.#deps.shows,
			exchange: this.#deps.exchange,
			name: session.slice(-8),
			ended,
			log: (message) => {
				// That a message waits and goes is in the record's times.
				if (!/^(transcript queued|send|sent)\b/.test(message))
					console.log(`[pixi talk ${session.slice(-8)}] ${message}`);
			},
		});
		this.#talk = talk;
		if (!this.#switches.voice) talk.mute(true);
		this.#stopView = () => void watch.stop();
		talk.follow(watch.value);
		watch.start(async (call) => {
			if (call.kind === "value") talk.follow(call.value);
		});
	}
}
