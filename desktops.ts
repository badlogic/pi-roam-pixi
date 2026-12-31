// Which machines have a desktop he can be seen on (`Desktops`): looked at when a session is to be made, and whenever he comes out.

import {
	allow,
	type Ctx,
	callerKeyOf,
	constant,
	deny,
	type FacetHost,
	idOf,
	type PiRoamPrincipal,
	sleep,
	str,
	ThingsList,
	until,
	type WorkspaceId,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { Machine, type MachineId, ThisDevice } from "@earendil-works/pi-roam/v1/environments";
import { callerOfPrincipal, OneThing, ServerRuntime, Things } from "@earendil-works/pi-roam/v1/server";
import { MachineConnections, machineAccess, reachMachine } from "@earendil-works/pi-roam/v1/server/environments";
import { SessionDefaultsKind } from "@earendil-works/pi-roam/v1/sessions";
import { Desktops, type FoundSystem, KnownSystems } from "./own.ts";
import { pixiPlugin } from "./plugin.ts";
import { SaidError } from "./said-error.ts";
import { findSystem } from "./systems.ts";

/** How long a machine may take to answer: whoever makes the session waits for it. */
const LOOK_MS = 6_000;

/** One row per machine that answered once. */
const Rows = pixiPlugin.table("systems", {
	version: 1,
	columns: { machine: str<MachineId>(), system: str<FoundSystem>() },
	key: ["machine"],
});

const NOBODY = deny("pixi: people and sessions' agents only");

/** Serves `Desktops` and what it remembers on `host`. */
export function serveDesktops(host: FacetHost<PiRoamPrincipal>): void {
	host.serve(KnownSystems, (_params, self) => {
		const rows = self.table(Rows);
		return {
			of: ({ machine }, ctx) => self.tx(async (tx) => (await tx.get(rows, { machine }))?.system ?? null, ctx),
			remember: (row, ctx) =>
				self.tx(async (tx) => {
					tx.put(rows, row);
					return null;
				}, ctx),
		};
	});

	host.serve(
		Desktops,
		({ workspace }, principal, _admitted, self) => {
			const things = self.get(Things, {});
			const known = self.get(KnownSystems, {});
			const keep = self.registry(MachineConnections);
			const runtime = self.registry(ServerRuntime);
			const caller = callerOfPrincipal(principal);
			/** The machine's system, remembered or found out now, and whether it answers. */
			const looked = async (machine: MachineId, ctx: Ctx<PiRoamPrincipal>) => {
				const before = await known.of({ machine }, ctx);
				// Nobody needs it, so nobody waits for it.
				if (before === "none") return { machine, system: before, isOffline: false };
				const offline = { machine, system: before ?? ("unknown" as const), isOffline: true };
				const look = async () => {
					const at = await reachMachine(things, keep.value, workspace, machine, ctx);
					if (at === undefined) return offline;
					if (before !== null) return { machine, system: before, isOffline: false };
					const system = await findSystem(at, machine, ctx).then(
						({ name }) => name,
						// He has no body for it; anything else is no answer.
						(error) => {
							if (error instanceof SaidError) return "none" as const;
							throw error;
						},
					);
					await known.remember({ machine, system }, ctx);
					return { machine, system, isOffline: false };
				};
				return Promise.race([look().catch(() => offline), sleep(LOOK_MS, ctx).then(() => offline)]);
			};
			return {
				look: async ({ machines }, ctx) => {
					const mine: MachineId[] = [];
					for (const machine of machines) {
						const answer = await things.answerOf(
							{ workspace, thing: machine, callerKey: callerKeyOf(caller) },
							ctx,
						);
						if (answer?.implements === Machine.name && machineAccess(caller, answer) === "use")
							mine.push(machine);
					}
					// Where a new session works there is nobody's secret, but only the server reads it for everyone.
					const usual = await runtime.value.host.root((root) => usualMachine(workspace, root), ctx);
					const [there, ...systems] = await Promise.all([usual, ...mine].map((machine) => looked(machine, ctx)));
					const { system } = there!;
					return {
						usual: system === "none" || system === "unknown" ? system : ("desktop" as const),
						systems,
					};
				},
			};
		},
		{ admit: (_params, { kind }) => constant(kind === "person" || kind === "worker" ? allow({}) : NOBODY) },
	);
}

/** The machine a new session in `workspace` works on where nobody says otherwise. */
async function usualMachine(workspace: WorkspaceId, root: Ctx<PiRoamPrincipal>): Promise<MachineId> {
	const list = await root.get(ThingsList, { workspace, kind: SessionDefaultsKind.name, from: "" });
	const { rows } = await until(list.list, () => true, root);
	const nearest = rows.findLast(({ hidden }) => !hidden);
	const thing = nearest && idOf(SessionDefaultsKind, nearest);
	if (thing !== undefined) {
		const held = withTicks(await root.get(SessionDefaultsKind.contract, { workspace, thing }), "read");
		const location = held && (await until(held.defaults, (now) => now !== undefined, root)).location;
		if (location) return location.kind === "folder" ? location.location.machine : location.machine;
	}
	// Else a scratch folder on this very computer.
	const device = await root.get(OneThing, { kind: ThisDevice.name });
	return (await until(device.thing, (id) => id !== "", root)) as MachineId;
}
