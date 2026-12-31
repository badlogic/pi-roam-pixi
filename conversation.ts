// A conversation by voice with whoever sits at the computer (`talk.ts`), as long as it is on: from the switch at his side or in his
// tab until somebody ends it, nobody can see him, the page of Pi takes the conversation over, or something is missing. It is off
// until somebody turns it on, and never comes back by itself. What is said is a message to the session, the answers are read aloud.

import { type Ctx, type PiRoamPrincipal, reportWarning, type SessionId, withTicks } from "@earendil-works/pi-roam/v1";
import { AgentConversation } from "@earendil-works/pi-roam/v1/sessions";
import type { Conversing } from "./contract.ts";
import { enter, type Whose } from "./room.ts";
import { Talk } from "./talk.ts";
import { type Ears, spokenOf } from "./voice.ts";
import type { DoorNow } from "./voice-door.ts";

/** Which of it is on. */
export type Switches = { readonly on: boolean; readonly mic: boolean; readonly voice: boolean };
export const OFF: Switches = { on: false, mic: false, voice: false };

/** No conversation. */
export const SILENT: Conversing = { ...OFF, phase: "off" };

/** Why it ended, where nobody ended it. */
export type Ended = "page" | "missing" | "gone" | "denied" | "microphone" | "failed";

export type ConversationDeps = {
	readonly door: DoorNow;
	readonly whose: Whose;
	readonly session: SessionId;
	readonly ears: Ears;
	/** Tells his body how the switches stand, and whether somebody is heard. */
	sets(now: Switches): void;
	hears(on: boolean): void;
	/** A message to the session, in the words somebody said. */
	send(text: string, requestId: string): Promise<unknown>;
	stop(): Promise<unknown>;
	/** Shows it in his tab. */
	shows(now: Conversing): void;
	/** It ended by itself. */
	ended(why: Ended): void;
};

/** The one conversation of a creature that is out. */
export class Conversation {
	readonly #deps: ConversationDeps;
	/** Each start another: what comes late from an old one is dropped. */
	#round = 0;
	#switches = OFF;
	#talk: Talk | undefined;
	#phase: Conversing["phase"] = "off";
	#stopView: (() => void) | undefined;

	constructor(deps: ConversationDeps) {
		this.#deps = deps;
	}

	get isOn(): boolean {
		return this.#switches.on;
	}

	/** Has the switches stand as `next`; `isHis`: his body has done so already. */
	set(next: Switches, isHis: boolean, ctx: Ctx<PiRoamPrincipal>): void {
		const before = this.#switches;
		this.#switches = next.on ? next : OFF;
		if (!isHis) this.#deps.sets(this.#switches);
		if (!next.on) {
			this.#close();
			this.#show("off");
			return;
		}
		if (before.on) {
			if (before.voice && !next.voice) this.#talk?.mute(true);
			if (!before.voice && next.voice) this.#talk?.mute(false);
			if (before.mic && !next.mic) this.#talk?.deaf();
			this.#show(this.#phase);
			return;
		}
		const round = ++this.#round;
		this.#show("starting");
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
		if (!this.isOn) return;
		if (is === "denied") this.#end("denied");
		else if (is === "missing") this.#end("microphone");
	}

	/** Says `text`, an agent's Markdown, besides his answers. */
	say(text: string): void {
		this.#talk?.say(spokenOf(text));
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
		this.#stopView?.();
		this.#stopView = undefined;
		this.#talk?.close();
		this.#talk = undefined;
	}

	#end(why: Ended): void {
		this.close();
		this.#deps.sets(OFF);
		this.#show("off");
		this.#deps.ended(why);
	}

	async #start(round: number, ctx: Ctx<PiRoamPrincipal>): Promise<void> {
		const { whose, session, door, ears } = this.#deps;
		const isOver = () => round !== this.#round;
		const room = await enter(door, whose, "en", () => !isOver() && this.#end("page"), ctx);
		if (isOver()) return room?.socket.close();
		if (room === undefined) return this.#end("missing");
		if (room.isShared()) {
			room.socket.close();
			return this.#end("page");
		}
		const feed = await ctx.get(AgentConversation, { session, conversation: whose.conversation as never });
		const view = withTicks(feed, "read")?.view;
		if (view === undefined) throw new Error("the conversation can't be read");
		const watch = await view.watch(ctx);
		if (isOver()) {
			void watch.stop();
			return room.socket.close();
		}
		const talk = new Talk({
			socket: room.socket,
			ears,
			send: this.#deps.send,
			stop: async () => {
				await this.#deps.stop();
				return { restored: [] };
			},
			shows: (phase) => {
				this.#deps.hears(phase === "hearing");
				this.#show(phase);
			},
			ended: () => !isOver() && this.#end("gone"),
			log: () => {},
		});
		this.#talk = talk;
		if (!this.#switches.voice) talk.mute(true);
		this.#stopView = () => void watch.stop();
		talk.follow(watch.value);
		watch.start(async (call) => {
			if (call.kind === "value") talk.follow(call.value);
		});
	}

	#show(phase: Conversing["phase"]): void {
		this.#phase = phase;
		this.#deps.shows({ ...this.#switches, phase });
	}
}
