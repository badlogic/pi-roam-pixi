// The plugin on the server: the creature kind and its kept state, the keeper of those that are out (`keeper.ts`), the object
// the agents' tools call, and the tools' switches.

import {
	allow,
	arr,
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
	str,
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
import type { Drawing } from "./drawing.ts";
import { serveKeeper } from "./keeper.ts";
import { changed, FIRST, finished, Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { AgentsCreature, CreatureState } from "./own.ts";
import { ownDrawing } from "./own-files.ts";
import { pixiPlugin } from "./plugin.ts";
import { SAVED_MAX, SavedLooks, serveSaved } from "./saved.ts";

/** The tools' switches, a value per thing. */
const Switches = pixiPlugin.thingValue(PixiToolsKind, "switches", switchesValue(PIXI_SWITCHES));

/**
 * Whether a creature is out, where he is, how he looks, how he looked before (the last one last) and whose he is
 * (the person who made him; made by nobody's hand, he himself). Made, he comes out at once.
 */
const State = pixiPlugin.thingValue(CreatureKind, "state", {
	version: 1,
	schema: obj({ out: bool(), where: Whereabouts, wears: Wears, before: arr(Wears), owner: str() }),
	empty: { out: true, where: { kind: "coming", machine: "", why: "" }, wears: FIRST, before: [], owner: "" },
});

/** How many looks from before are kept. */
const BEFORE_MAX = 20;

/** How long what is changed on a look may be, as JSON. */
const CHANGES_MAX = 32 * 1024;

export default defineFacet((host) => {
	serveToolSwitches(host, PixiToolsKind, PIXI_SWITCHES, Switches);
	serveSelections(host, [Creatures]);
	serveSaved(host);
	const keeper = serveKeeper(host);

	thingServer(host, CreatureKind, {
		values: [State],
		implement: ({ thing, self }) => {
			const state = State.at(self, thing);
			const store = self.get(SavedLooks, {});
			const ownerOf = (now: { readonly owner: string }) => now.owner || thing;
			const saved = () =>
				self.liveQuery(
					store.looks.of,
					self.derive([state.value], ([now]) => ({ owner: ownerOf(now) })),
					{ first: SAVED_MAX },
				);
			const owner = () => ownerOf(state.value.value);
			const savedNow = async (ctx: Ctx<PiRoamPrincipal>) => store.all({ owner: owner() }, ctx);
			return {
				out: () => self.derive([state.value], ([now]) => now.out),
				where: () => self.derive([state.value], ([now]) => now.where),
				wears: () => self.derive([state.value], ([now]) => now.wears),
				saved: () => self.derive([saved()], ([{ rows }]) => rows),
				before: () => self.derive([state.value], ([now]) => now.before.length),
				setOut: ({ out }, ctx) => state.update((now) => ({ ...now, out }), ctx),
				change: async (change, ctx) => {
					const known = await savedNow(ctx);
					const drawing = await ownDrawing();
					return state.update((now) => {
						const wears = checked(drawing, () => changed(now.wears, change, known));
						return { ...now, wears, before: [...now.before, now.wears].slice(-BEFORE_MAX) };
					}, ctx);
				},
				back: (_args, ctx) =>
					state.update((now) => {
						const wears = now.before.at(-1);
						if (wears === undefined) throw invalid("args", "this is his first look: there is none before it");
						return { ...now, wears, before: now.before.slice(0, -1) };
					}, ctx),
				save: async ({ name }, ctx) => {
					const known = await savedNow(ctx);
					if (known.length >= SAVED_MAX && !known.some((look) => look.name === name))
						throw invalid(
							"args",
							`${SAVED_MAX} looks are saved, which is all there is room for: forget one first`,
						);
					const { wears } = state.value.value;
					return store.save(
						{ owner: owner(), name, wears: { ...wears, changes: { ...wears.changes, name } } },
						ctx,
					);
				},
				forget: ({ name }, ctx) => store.forget({ owner: owner(), name }, ctx),
			};
		},
		making: async ({ thing, workspace, input, by }, ctx) => {
			const { kind } = await ctx.get(WorkspaceKindOf, { workspace });
			if ((await until(kind, (now) => now !== undefined, ctx)) !== SessionWorkspace.name)
				throw invalid("args", `${NAME} belongs in a session`, { message: messages.message("notASession") });
			// An agent's own Pixi belongs to whom the one in its session does.
			const maker = by.kind === "agent" ? await creatureOf(by.session, ctx) : undefined;
			const owner =
				by.kind === "person"
					? by.person
					: maker === undefined
						? thing
						: await (await ctx.get(CreatureState, { creature: maker })).owner({}, ctx);
			const rows = await (await ctx.get(SavedLooks, {})).all({ owner }, ctx);
			const drawing = await ownDrawing();
			const wears = checked(drawing, () => changed(FIRST, input, rows));
			await (await ctx.get(CreatureState, { creature: thing })).start({ owner, wears }, ctx);
		},
	});

	host.serve(CreatureState, ({ creature }, self) => {
		const state = State.at(self, creature);
		return {
			start: (first, ctx) => state.update((now) => ({ ...now, ...first }), ctx),
			owner: async () => state.value.value.owner || creature,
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

/** The look `make` answers, once `drawing` could put it on; else refused with what is wrong with it. */
function checked(drawing: Drawing, make: () => Wears): Wears {
	let wears: Wears;
	try {
		wears = make();
	} catch (error) {
		throw invalid("args", error instanceof Error ? error.message : String(error));
	}
	const size = JSON.stringify(wears.changes).length;
	if (size > CHANGES_MAX)
		throw invalid("args", `the changes are ${size} characters, at most ${CHANGES_MAX}: leave something out`);
	const whole = finished(wears);
	const wrong = whole === undefined ? "a look he has parts of is no longer there" : drawing.wear(whole);
	if (wrong !== undefined) throw invalid("args", wrong);
	return wears;
}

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
