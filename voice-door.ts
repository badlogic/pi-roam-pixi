// The Voice mode plugin's door as he uses it (`badlogic.voice`): speech for other plugins' server code. Restated here instead
// of imported, as he works without that plugin: Pi Roam binds a registry by its name and version, and while the plugin isn't there,
// there is no door. The door hands out no address and no token, and checks no caller.

import {
	type Ctx,
	contribute,
	type FacetHost,
	type PersonId,
	type PiRoamPrincipal,
	plugin,
	type SessionId,
	type Watchable,
	type WorkspaceId,
} from "@earendil-works/pi-roam/v1";
import type { ConversationKey } from "@earendil-works/pi-roam/v1/harness";
import { ServerRuntime } from "@earendil-works/pi-roam/v1/server";
import { pixiPlugin } from "./plugin.ts";

/** Whom a room is told it talks with, and in which language it speaks to them. */
export type RoomPerson = { readonly id: string; readonly name: string; readonly language: string };

/** How far a Speech service is (the plugin's `Setup`). */
export type SpeechState = "ready" | "unasked" | "starting" | "downloading" | "failed" | "elsewhere";

/** What goes on in a talk. */
export type TalkPhase = "listening" | "hearing" | "thinking" | "speaking";

/**
 * Why a talk ended by itself, or can't begin. `page`: somebody talks or dictates in the page of Pi; `missing`: speech can't be used now;
 * `mayNot`: the person may not write there, or no longer; `gone`: the speech service went away; `replaced`: that plugin is being
 * replaced, its new door begins anew; `taken`: another talk is on with that agent; `failed`: the server's log says more.
 */
export type TalkEnd = "page" | "missing" | "mayNot" | "gone" | "replaced" | "taken" | "failed";

/** What a talk is with, and what it calls meanwhile. */
export type TalkStart = {
	readonly session: SessionId;
	readonly conversation: ConversationKey;
	readonly person: PersonId;
	/** Left out: English or German, whichever each answer is. */
	readonly language?: string | undefined;
	/** Places the person's words as the caller's message; called again with the same id after a lost link. */
	send(text: string, requestId: string): Promise<unknown>;
	/** Another piece of his voice, 16 bit samples of one channel, little endian: after the one before. */
	play(rate: number, samples: Uint8Array): void;
	/** What wasn't played yet is dropped. */
	hush(): void;
	phase(now: TalkPhase): void;
	/** What the person said, also while they say it, and the answer as it is written; `done`: the agent is through with it. */
	words(now: {
		readonly mine: string;
		readonly answer: string;
		readonly thinks: boolean;
		readonly done: boolean;
	}): void;
	/** It ended by itself; nothing is called after it. */
	ended(why: TalkEnd): void;
};

/** A talk that is on. */
export type Talk = {
	/** What the microphone hears: 16,000 samples a second, as `play`'s, without his own voice. */
	hear(samples: Uint8Array): void;
	/** The microphone was closed; the next `hear` opens it again. */
	deaf(): void;
	/** Answers are only written. */
	mute(on: boolean): void;
	/** The person wrote instead, and the caller sent it; empty: something else the agent answers. */
	typed(text: string): void;
	/** Says `markdown` besides the answers, at most so many characters. */
	say(markdown: string, most?: number): void;
	/** Ends what is being said, and reads none of the answers there are any further. */
	cut(why: string): void;
	close(): void;
};

/** Something to read aloud. */
export type Saying = Pick<TalkStart, "session" | "person" | "language" | "play" | "hush"> & {
	readonly markdown: string;
	readonly most?: number;
};

/** Speech at a place, through whichever Speech service counts there. */
export type SpeechDoor = {
	at(workspace: WorkspaceId, ctx: Ctx): Promise<string | undefined>;
	look(speech: string, ctx: Ctx): Promise<{ readonly state: SpeechState }>;
	/** A socket into `room`, in the voice chosen for `speech`; `undefined` while it can't be used. The caller closes it. */
	room(speech: string, room: string, person: RoomPerson, ctx: Ctx): Promise<WebSocket | undefined>;
	/**
	 * Whether voice mode or dictation is on in the page for `session`, for anybody, muted too, live; rooms of `room` don't count.
	 * What it answers stays right when that plugin is replaced.
	 */
	watching?(at: { readonly session: SessionId }, ctx: Ctx): Promise<Watchable<boolean>>;
	/**
	 * Runs a talk: the room, whose turn it is, what interrupts, his echo, the answers read aloud, what the agent is told of it. Answered
	 * once it is on, or with why it can't begin. `ctx` has to end with the talk. Not there in older versions of that plugin.
	 */
	talk?(start: TalkStart, ctx: Ctx): Promise<Talk | TalkEnd>;
	/** Reads `markdown` aloud once, outside a talk; answers how to stop it, or nothing where the page talks or there is no speech. */
	say?(what: Saying, ctx: Ctx): Promise<(() => void) | undefined>;
};

const SpeechDoors = plugin("badlogic.voice").registry<SpeechDoor, SpeechDoor | undefined>("door", { version: 1 });

/** The door as it is now; `undefined` while the Voice mode plugin isn't there. */
export type DoorNow = () => SpeechDoor | undefined;

/** Looks it up at each use and never waits for it: a wait for what isn't installed would be reported as a mistake. */
export function findDoor(host: FacetHost<PiRoamPrincipal>): DoorNow {
	let now: DoorNow = () => undefined;
	contribute(host, pixiPlugin.id("speech-door"), (self) => {
		const runtime = self.registry(ServerRuntime);
		now = () => runtime.value.host.usableRegistry(SpeechDoors)?.value;
	});
	return () => now();
}

/** Whether that plugin is there, but too old to run a talk for him. */
export const isOutdated = (door: SpeechDoor | undefined): boolean => door !== undefined && door.talk === undefined;

/** Whether he can speak at `workspace`: `missing`, no Voice mode plugin, or one too old for him; `unset`, nobody set speech up; `going`, on its way. */
export async function voiceStateAt(door: SpeechDoor | undefined, workspace: WorkspaceId, ctx: Ctx) {
	if (door === undefined || isOutdated(door)) return "missing" as const;
	const speech = await door.at(workspace, ctx);
	if (speech === undefined) return "unset" as const;
	const { state } = await door.look(speech, ctx);
	if (state === "ready") return "ready" as const;
	return state === "starting" || state === "downloading" ? ("going" as const) : ("unset" as const);
}
