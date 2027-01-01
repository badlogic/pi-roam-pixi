// Talking with whoever sits at the computer, or taking down what they dictate (`dictation.ts`): from the button in his bubble until it is
// pressed again, nobody can see him, the page of Pi takes the conversation over, or something is missing. His bubble may be closed
// meanwhile. It is off until somebody turns it on, and never comes back by itself. The talk itself is run by the Voice mode plugin
// (`SpeechDoor.talk`): who speaks when, what interrupts, what is read aloud. Here is when it is on, and what of it goes to his body.

import {
	type Ctx,
	type PersonId,
	type PiRoamPrincipal,
	reportWarning,
	type SessionId,
	sleep,
	untilAborted,
} from "@earendil-works/pi-roam/v1";
import type { ConversationKey } from "@earendil-works/pi-roam/v1/harness";
import type { VoiceState } from "./contract.ts";
import { Dictation } from "./dictation.ts";
import { enter, type Whose } from "./room.ts";
import { type Ears, type Part, SPOKEN_MAX } from "./voice.ts";
import { type DoorNow, isOutdated, type Talk, type TalkEnd, type TalkPhase, voiceStateAt } from "./voice-door.ts";

/** What is on: nothing (`write`), a talk or a dictation; whether the microphone is open and he is heard. */
export type Switches = {
	readonly mode: "write" | "talk" | "dictate";
	readonly mic: boolean;
	readonly voice: boolean;
};
export const OFF: Switches = { mode: "write", mic: false, voice: false };

/** What goes on, for his face and his light; `starting`: it isn't on yet. */
export type Phase = "starting" | TalkPhase;

/** Why it ended, where nobody ended it; `outdated`: the Voice mode plugin is too old for him. */
export type Ended =
	| Exclude<TalkEnd, "missing" | "replaced">
	| Exclude<VoiceState, "ready">
	| "outdated"
	| "denied"
	| "microphone";

export type ConversationDeps = {
	readonly door: DoorNow;
	readonly whose: Whose;
	readonly session: SessionId;
	readonly ears: Ears;
	/** Runs what goes on beside a talk and ends with it. */
	readonly part: Part;
	/** Tells his body how the switches stand, and what goes on. */
	sets(now: Switches): void;
	shows(phase: Phase): void;
	/**
	 * What stands in his bubble now: what the person said, as it is understood so far, and his answer as far as it is written. `thinks`: it
	 * is on its way; `isDone`: that is all of it.
	 */
	exchange(mine: string, text: string, thinks: boolean, isDone: boolean): void;
	/** Words for the field. */
	dictated(text: string, done: boolean): void;
	/** A message to the session, in the words somebody said. */
	send(text: string, requestId: string): Promise<unknown>;
	/** It ended by itself. */
	ended(why: Ended): void;
};

/** How often the door is looked for again while that plugin is being replaced, and how long. */
const AGAIN_MS = 200;
const REPLACED_MS = 10_000;

/** The one conversation of a creature that is out. */
export class Conversation {
	readonly #deps: ConversationDeps;
	/** Each start another: what comes late from an old one is dropped. */
	#round = 0;
	#switches = OFF;
	#talk: Talk | undefined;
	#dictation: Dictation | undefined;
	/** Ends the talk, also while it begins. */
	#during: AbortController | undefined;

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
			if (before.voice !== next.voice) this.#talk?.mute(!next.voice);
			if (before.mic && !next.mic) (this.#talk ?? this.#dictation)?.deaf();
			return;
		}
		this.#close();
		if (next.mode === "talk") this.#begin(ctx);
		if (next.mode === "dictate") this.#dictate(ctx);
	}

	/** What the microphone hears. */
	hear(samples: Uint8Array): void {
		if (this.#switches.mic) (this.#talk ?? this.#dictation)?.hear(samples);
	}

	/** What became of the microphone. */
	mic(is: string): void {
		if (this.mode === "write") return;
		if (is === "denied") this.#end("denied");
		else if (is === "missing") this.#end("microphone");
	}

	/** Says `text`, an agent's Markdown, besides his answers. */
	say(text: string): void {
		this.#talk?.say(text, SPOKEN_MAX);
	}

	/** The person wrote `text` instead of saying it; empty: the agent is to answer something else. */
	typed(text: string): void {
		this.#talk?.typed(text);
	}

	/** What he says stops; the conversation goes on. */
	cut(why: string): void {
		this.#talk?.cut(why);
	}

	/** His body is gone. */
	close(): void {
		this.#switches = OFF;
		this.#close();
	}

	#close(): void {
		this.#round++;
		this.#during?.abort();
		this.#during = undefined;
		this.#talk?.close();
		this.#talk = undefined;
		this.#dictation?.close();
		this.#dictation = undefined;
	}

	#end(why: Ended): void {
		this.close();
		this.#deps.sets(OFF);
		this.#deps.ended(why);
	}

	/** Ends it unless it is over since `round`, in words of why there is no speech here. */
	async #endMissing(round: number, ctx: Ctx<PiRoamPrincipal>): Promise<void> {
		const { door, whose } = this.#deps;
		const state = isOutdated(door()) ? "outdated" : await voiceStateAt(door(), whose.workspace, ctx);
		if (round === this.#round) this.#end(state === "ready" ? "gone" : state);
	}

	#failed(round: number, error: unknown, ctx: Ctx): void {
		if (round !== this.#round || ctx.abortSignal?.aborted === true) return;
		reportWarning(`pixi: the conversation did not start: ${String(error)}`, ctx);
		this.#end("failed");
	}

	/** Has the Voice mode plugin run a talk, until this round is over. Until `patient` it may still be coming back (`#again`). */
	#begin(ctx: Ctx<PiRoamPrincipal>, patient = 0): void {
		const round = ++this.#round;
		const during = new AbortController();
		this.#during = during;
		const isOver = () => round !== this.#round;
		const { door, session, whose, ears, part, shows, exchange, send } = this.#deps;
		const ended = (why: TalkEnd): void => {
			if (isOver()) return;
			if (why === "replaced") void this.#again(round, Date.now() + REPLACED_MS, ctx);
			else if (why === "missing" && Date.now() < patient) void this.#again(round, patient, ctx);
			else if (why === "missing")
				void this.#endMissing(round, ctx).catch((error) => this.#failed(round, error, ctx));
			else this.#end(why);
		};
		void part(async (own) => {
			const talk = await door()?.talk?.(
				{
					session,
					conversation: whose.conversation as ConversationKey,
					person: whose.person as PersonId,
					send,
					play: (rate, samples) => !isOver() && ears.play(rate, samples),
					hush: () => !isOver() && ears.hush(),
					phase: (now) => !isOver() && shows(now),
					words: ({ mine, answer, thinks, done }) => !isOver() && exchange(mine, answer, thinks, done),
					ended,
				},
				own,
			);
			if (talk === undefined) return ended("missing");
			if (typeof talk === "string") return ended(talk);
			if (isOver()) return talk.close();
			this.#talk = talk;
			if (!this.#switches.voice) talk.mute(true);
			await untilAborted(own).finally(() => talk.close());
		}, during.signal).catch((error) => !during.signal.aborted && this.#failed(round, error, ctx));
	}

	/** The Voice mode plugin is being replaced: nobody ended the talk, so it begins anew with the next one's door, tried until `patient`. */
	async #again(round: number, patient: number, ctx: Ctx<PiRoamPrincipal>): Promise<void> {
		this.#talk = undefined;
		this.#during?.abort();
		this.#deps.shows("starting");
		while (Date.now() < patient) {
			await sleep(AGAIN_MS, ctx).catch(() => {});
			if (round !== this.#round || ctx.abortSignal?.aborted === true) return;
			if (this.#deps.door()?.talk !== undefined) return this.#begin(ctx, patient);
		}
		await this.#endMissing(round, ctx).catch((error) => this.#failed(round, error, ctx));
	}

	/** Has what is said go into his field, until this round is over. */
	#dictate(ctx: Ctx<PiRoamPrincipal>): void {
		const round = ++this.#round;
		const isOver = () => round !== this.#round;
		const { door, whose, dictated, shows } = this.#deps;
		const start = async () => {
			const room = await enter(door, whose, () => !isOver() && this.#end("page"), ctx);
			if (isOver()) {
				if (room instanceof WebSocket) room.close();
				return;
			}
			if (room === undefined) return this.#endMissing(round, ctx);
			if (room === "page") return this.#end("page");
			this.#dictation = new Dictation({
				socket: room,
				dictated,
				shows,
				ended: () => !isOver() && this.#end("gone"),
			});
		};
		void start().catch((error) => this.#failed(round, error, ctx));
	}
}
