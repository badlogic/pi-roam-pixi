// The plugin on the server: the creature kind and its kept state, the keeper of those that are out (`keeper.ts`), the object
// the agents' tools call, and the tools' switches.

import {
	allow,
	bool,
	type Ctx,
	callerKeyOf,
	constant,
	defineFacet,
	deny,
	idOf,
	invalid,
	obj,
	type PiRoamPrincipal,
	type SessionId,
	ThingsList,
	until,
	type WorkspaceId,
} from "@earendil-works/pi-roam/v1";
import { switchesValue } from "@earendil-works/pi-roam/v1/harness";
import {
	callerOfPrincipal,
	Gives,
	serveSelections,
	thingServer,
	WorkspaceKindOf,
} from "@earendil-works/pi-roam/v1/server";
import { serveToolSwitches } from "@earendil-works/pi-roam/v1/server/harness";
import { SessionWorkspace } from "@earendil-works/pi-roam/v1/sessions";
import { CreatureKind, Creatures, PIXI_SWITCHES, PixiToolsKind, Whereabouts } from "./contract.ts";
import { serveKeeper } from "./keeper.ts";
import { FIRST, READY, Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { AgentsCreature, CreatureState } from "./own.ts";
import { pixiPlugin } from "./plugin.ts";

/** The tools' switches, a value per thing. */
const Switches = pixiPlugin.thingValue(PixiToolsKind, "switches", switchesValue(PIXI_SWITCHES));

/** Whether a creature is out, where he is and how he looks; made, he comes out at once. */
const State = pixiPlugin.thingValue(CreatureKind, "state", {
	version: 1,
	schema: obj({ out: bool(), where: Whereabouts, wears: Wears }),
	empty: { out: true, where: { kind: "coming", machine: "", why: "" }, wears: FIRST },
});

export default defineFacet((host) => {
	serveToolSwitches(host, PixiToolsKind, PIXI_SWITCHES, Switches);
	serveSelections(host, [Creatures]);
	const keeper = serveKeeper(host);

	thingServer(host, CreatureKind, {
		values: [State],
		implement: ({ thing, self }) => {
			const state = State.at(self, thing);
			return {
				out: () => self.derive([state.value], ([now]) => now.out),
				where: () => self.derive([state.value], ([now]) => now.where),
				wears: () => self.derive([state.value], ([now]) => now.wears),
				setOut: ({ out }, ctx) => state.update((now) => ({ ...now, out }), ctx),
				wear: async (wears, ctx) => {
					if (!READY.has(wears.look))
						throw invalid("args", `there is no look "${wears.look}"; there are ${[...READY.keys()].join(", ")}`);
					const size = JSON.stringify(wears.changes).length;
					if (size > CHANGES_MAX)
						throw invalid(
							"args",
							`the changes are ${size} characters, at most ${CHANGES_MAX}: leave something out`,
						);
					return state.update((now) => ({ ...now, wears }), ctx);
				},
			};
		},
		making: async ({ workspace }, ctx) => {
			const { kind } = await ctx.get(WorkspaceKindOf, { workspace });
			if ((await until(kind, (now) => now !== undefined, ctx)) !== SessionWorkspace.name)
				throw invalid("args", `${NAME} belongs in a session`, { message: messages.message("notASession") });
		},
	});

	host.serve(CreatureState, ({ creature }, self) => {
		const state = State.at(self, creature);
		return {
			setWhere: ({ where }, ctx) => state.update((now) => ({ ...now, where }), ctx),
		};
	});

	host.serve(
		AgentsCreature,
		({ session }) => ({
			creature: async (_args, ctx) => (await creatureOf(session, ctx)) ?? null,
			run: async ({ command }, ctx) => {
				try {
					return { answer: JSON.stringify(await keeper().run(session, command, ctx)) };
				} catch (error) {
					ctx.abortSignal?.throwIfAborted();
					throw invalid("args", `${NAME}: ${error instanceof Error ? error.message : String(error)}`);
				}
			},
		}),
		{
			admit: ({ session }, principal, self) => {
				if (principal.kind !== "worker" || principal.session !== session) return constant(NOT_AGENTS);
				const given = self.get(Gives, {
					workspace: placeOf(session),
					callerKey: callerKeyOf(callerOfPrincipal(principal)),
				});
				return self.derive([given.answers], ([answers]) => {
					const uses = Object.values(answers).some(
						({ kind, ticks }) => kind === PixiToolsKind.name && ticks.includes("use"),
					);
					return uses ? allow({}) : NO_TOOLS;
				});
			},
		},
	);
});

/** How long what is changed on a look may be, as JSON. */
const CHANGES_MAX = 32 * 1024;

const NOT_AGENTS = deny("pixi: a session's own agents only");
const NO_TOOLS = deny(`pixi: ${NAME}'s tools are not given here`, messages.message("toolsHidden"));

/** The session's creature, the first there. */
async function creatureOf(session: SessionId, ctx: Ctx<PiRoamPrincipal>) {
	const held = await ctx.get(ThingsList, { workspace: placeOf(session), kind: CreatureKind.name, from: "here" });
	const { rows } = await until(held.list, () => true, ctx);
	return rows.map((row) => idOf(CreatureKind, row)).find((id) => id !== undefined);
}

/** Session `session` as the workspace it is, by the same id. */
const placeOf = (session: SessionId): WorkspaceId => session as unknown as WorkspaceId;
