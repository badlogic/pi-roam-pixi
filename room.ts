// A room of the Voice mode plugin for a session's person, unless somebody talks or dictates in the page of Pi there: one conversation
// has one voice, and the page's goes first. The only place that knows how that is found out:
//
// - from 0.4.1 on the plugin's door says it (`watching`), and he has a room of his own;
// - before, he enters the room of its page (`bridge.ts` there, `roomOf`) and sees there whether somebody else is in it. That misses
//   dictation. It can go once nobody has 0.4.0 any more.

import { createHash } from "node:crypto";
import { type Ctx, sessionOf, until, type Watchable, type WorkspaceId, withCancel } from "@earendil-works/pi-roam/v1";
import type { DoorNow } from "./voice-door.ts";

/** How long a room may take to let him in. */
const ENTERS_MS = 10_000;

/** Whose conversation it is: the session, its main conversation, and the person whose creature he is. */
export type Whose = { readonly workspace: WorkspaceId; readonly conversation: string; readonly person: string };

const hashed = (text: string): string => createHash("sha256").update(text).digest("hex").slice(0, 40);

/** What a room says of who is there. */
type Member = { readonly id: string; readonly connections: number };
type Told = { readonly type: string; readonly you?: Member; readonly member?: Member };

/**
 * Enters it, or answers `page`: somebody talks or dictates in the page; or nothing: there is no speech here. `left` is called when
 * somebody begins to in the page while he is in: he is out then.
 */
export async function enter(
	door: DoorNow,
	whose: Whose,
	language: string,
	left: () => void,
	ctx: Ctx,
): Promise<WebSocket | "page" | undefined> {
	const now = door();
	const speech = await now?.at(whose.workspace, ctx);
	if (now === undefined || speech === undefined) return undefined;
	const page = await now.watching?.({ session: sessionOf(whose.workspace) }, ctx);
	if (page?.value) return "page";
	const name =
		page === undefined
			? `p2-roam-${hashed(`${whose.workspace}/${whose.conversation}/${whose.person}`)}`
			: `p2-pixi-${hashed(`${whose.workspace}/${whose.person}`)}`;
	const socket = await now.room(speech, name, { id: whose.person, name: "Pixi's person", language }, ctx);
	if (socket === undefined) return undefined;
	socket.binaryType = "arraybuffer";
	const { promise, resolve } = Promise.withResolvers<"in" | "page" | "out">();
	/** Somebody is in the page: he leaves, or doesn't come in. */
	let isIn = false;
	const yields = () => {
		resolve("page");
		if (isIn) {
			isIn = false;
			left();
		}
		socket.close();
	};
	const isPage = ({ connections }: Member) => page === undefined && connections > 1;
	socket.addEventListener("message", ({ data }) => {
		if (typeof data !== "string") return;
		// The plugin's own server speaks its protocol.
		const { type, you, member } = JSON.parse(data) as Told;
		const me = type === "welcome" ? you : member?.id === whose.person ? member : undefined;
		if (me !== undefined && isPage(me)) yields();
		else if (type === "welcome") resolve("in");
	});
	for (const end of ["close", "error"] as const) socket.addEventListener(end, () => resolve("out"), { once: true });
	if (page !== undefined) follow(page, socket, yields, ctx);
	const timer = setTimeout(() => resolve("out"), ENTERS_MS);
	const how = await promise;
	clearTimeout(timer);
	isIn = how === "in";
	if (isIn) return socket;
	socket.close();
	return how === "page" ? "page" : undefined;
}

/** Calls `yields` once `page` says that somebody talks or dictates there, for as long as `socket` is open. */
function follow(page: Watchable<boolean>, socket: WebSocket, yields: () => void, ctx: Ctx): void {
	const { context, cancel } = withCancel(ctx);
	socket.addEventListener("close", () => cancel(), { once: true });
	// It ends with the socket; the plugin itself gone, nobody is in its page.
	until(page, (on) => on, context).then(yields, () => {});
}
