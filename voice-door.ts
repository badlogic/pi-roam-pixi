// The Voice mode plugin's door as he uses it (`badlogic.voice`, 0.4.0 and newer): speech for other plugins' server code. Restated here instead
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

/** Speech at a place, through whichever Speech service counts there. */
export type SpeechDoor = {
	at(workspace: WorkspaceId, ctx: Ctx): Promise<string | undefined>;
	look(speech: string, ctx: Ctx): Promise<{ readonly state: SpeechState }>;
	/** A socket into `room`, in the voice chosen for `speech`; `undefined` while it can't be used. The caller closes it. */
	room(speech: string, room: string, person: RoomPerson, ctx: Ctx): Promise<WebSocket | undefined>;
	/**
	 * Whether voice mode or dictation is on in the page for `session`, for anybody, muted too, live; rooms of `room` don't count.
	 * Not there before 0.4.1. What it answers stays right when that plugin is replaced.
	 */
	watching?(at: { readonly session: SessionId }, ctx: Ctx): Promise<Watchable<boolean>>;
	/**
	 * Has the agent of `conversation` know that `person` talks with it by voice, until the answered call or until `ctx` ends, whichever
	 * is first: `ctx` has to end with the talk. It answers once the agent is told, or after 3 seconds. Refused for a person who may not
	 * send there as it begins; that they still may is the caller's to look after. Not there before 0.4.2.
	 */
	speaking?(
		at: {
			readonly session: SessionId;
			readonly conversation: ConversationKey;
			readonly person: PersonId;
			readonly language?: string | undefined;
		},
		ctx: Ctx,
	): Promise<() => void>;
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

/** Whether he can speak at `workspace`: `missing`, no Voice mode plugin; `unset`, nobody set speech up; `going`, on its way. */
export async function voiceStateAt(door: SpeechDoor | undefined, workspace: WorkspaceId, ctx: Ctx) {
	if (door === undefined) return "missing" as const;
	const speech = await door.at(workspace, ctx);
	if (speech === undefined) return "unset" as const;
	const { state } = await door.look(speech, ctx);
	if (state === "ready") return "ready" as const;
	return state === "starting" || state === "downloading" ? ("going" as const) : ("unset" as const);
}
