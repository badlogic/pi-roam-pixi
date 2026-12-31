// A room of the Voice mode plugin for a session's person: the same one its page enters for that conversation (`bridge.ts` there,
// `roomOf`), so that each sees when the other is there. One conversation has one voice, and the page's goes first.

import { createHash } from "node:crypto";
import type { Ctx, WorkspaceId } from "@earendil-works/pi-roam/v1";
import type { DoorNow } from "./voice-door.ts";

/** How long a room may take to let him in. */
const ENTERS_MS = 10_000;

/** Whose conversation it is: the session, its main conversation, and the person whose creature he is. */
export type Whose = { readonly workspace: WorkspaceId; readonly conversation: string; readonly person: string };

/** A room he is in. */
export type Room = {
	readonly socket: WebSocket;
	/** Whether Pi's page speaks and listens in this conversation, too. */
	isShared(): boolean;
};

const nameOf = ({ workspace, conversation, person }: Whose): string =>
	`p2-roam-${createHash("sha256").update(`${workspace}/${conversation}/${person}`).digest("hex").slice(0, 40)}`;

/** What a room says of who is there. */
type Member = { readonly id: string; readonly connections: number };
type Told = { readonly type: string; readonly you?: Member; readonly member?: Member };

/** Enters it; none: there is no speech here. `shared` is called when the page comes in later. */
export async function enter(
	door: DoorNow,
	whose: Whose,
	language: string,
	shared: () => void,
	ctx: Ctx,
): Promise<Room | undefined> {
	const now = door();
	const speech = await now?.at(whose.workspace, ctx);
	if (now === undefined || speech === undefined) return undefined;
	const person = { id: whose.person, name: "Pixi's person", language };
	const socket = await now.room(speech, nameOf(whose), person, ctx);
	if (socket === undefined) return undefined;
	socket.binaryType = "arraybuffer";
	const { promise, resolve } = Promise.withResolvers<boolean>();
	let isShared = false;
	socket.addEventListener("message", ({ data }) => {
		if (typeof data !== "string") return;
		// The plugin's own server speaks its protocol.
		const { type, you, member } = JSON.parse(data) as Told;
		const me = type === "welcome" ? you : member?.id === whose.person ? member : undefined;
		if (me !== undefined) {
			const before = isShared;
			isShared = me.connections > 1;
			if (type !== "welcome" && isShared && !before) shared();
		}
		if (type === "welcome") resolve(true);
	});
	for (const end of ["close", "error"] as const) socket.addEventListener(end, () => resolve(false), { once: true });
	const timer = setTimeout(() => resolve(false), ENTERS_MS);
	const isIn = await promise;
	clearTimeout(timer);
	if (isIn) return { socket, isShared: () => isShared };
	socket.close();
	return undefined;
}
