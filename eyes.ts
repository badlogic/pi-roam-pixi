// What Pixi sees of a window he was put on: read through the Computer use plugin (`badlogic.mac-cu`), as elements, never as a picture. Its
// object for a session's agents (`AgentComputers` in its `own.ts`) is open to that session's own worker, so the reading is done there
// (`Eyes`), with exactly the rights and switches the agents have: where they may not read a window, he can't either. Without that
// plugin, or where it may not, there is no reading, and why is said.

import {
	allow,
	type Ctx,
	constant,
	deny,
	type FacetHost,
	method,
	obj,
	opt,
	type PiRoamPrincipal,
	Session,
	SessionId,
	str,
} from "@earendil-works/pi-roam/v1";
import { MachineId } from "@earendil-works/pi-roam/v1/environments";
import { AgentComputers } from "./computer-door.ts";
import { pixiPlugin } from "./plugin.ts";

/** Reads a window for the keeper, as the session's own agents could; on the session's worker, for the server alone. */
export const Eyes = pixiPlugin.remote("eyes", {
	version: 1,
	params: { session: SessionId },
	hostAddress: ({ session }) => Session({ session }),
	admission: obj({}),
	state: {},
	methods: {
		/** `answer`: the computer use plugin's JSON; else `why` there is none. */
		read: method(
			obj({ machine: MachineId, app: str(), window: str() }),
			obj({ answer: opt(str()), why: opt(str()) }),
		),
	},
});

/** More elements than the outline of any window takes. */
const MOST = 800;
/** A browser that has to be woken takes two seconds, and a program that is busy may never answer. */
const READS_MS = 10_000;

/** Serves `Eyes` on a session's worker. */
export function serveEyes(host: FacetHost<PiRoamPrincipal>): void {
	host.serve(
		Eyes,
		({ session }) => ({
			read: async ({ machine, app, window }, ctx) => {
				try {
					return { answer: await read(session, { machine, app, window }, ctx) };
				} catch (error) {
					ctx.abortSignal?.throwIfAborted();
					return { why: (error instanceof Error ? error.message : String(error)).slice(0, 300) };
				}
			},
		}),
		{
			admit: (_params, principal) =>
				constant(principal.kind === "server" ? allow({}) : deny("pixi: for the server alone")),
		},
	);
}

async function read(session: SessionId, where: { machine: MachineId; app: string; window: string }, ctx: Ctx) {
	const { machine, app, window } = where;
	let timer: ReturnType<typeof setTimeout> | undefined;
	const late = new Promise<never>((_, reject) => {
		timer = setTimeout(() => reject(new Error("it took too long")), READS_MS);
	});
	const asked = (async () => {
		const computers = await ctx.get(AgentComputers, { session });
		return (await computers.run({ machine, command: { do: "tree", app, window, limit: MOST } }, ctx)).answer;
	})();
	asked.catch(() => {});
	try {
		return await Promise.race([asked, late]);
	} finally {
		clearTimeout(timer);
	}
}
