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
	ShareList,
	type Source,
	type Static,
	str,
	type ThingId,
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
import {
	type CreatureId,
	CreatureKind,
	Creatures,
	FolderOn,
	KeyLetter,
	PIXI_SWITCHES,
	PixiToolsKind,
	SETUP,
	Unread,
	Whereabouts,
} from "./contract.ts";
import { serveDesktops } from "./desktops.ts";
import type { Drawing } from "./drawing.ts";
import { serveKeeper } from "./keeper.ts";
import { UNREAD } from "./look-at.ts";
import { changed, FIRST, finished, Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { AgentsCreature, CreatureState } from "./own.ts";
import { ownDrawing } from "./own-files.ts";
import { FRESH, inherited, KeptPersonality, rewritten, told, undone } from "./personality.ts";
import { pixiPlugin } from "./plugin.ts";
import { SAVED_MAX, SavedLooks, serveSaved } from "./saved.ts";
import { findDoor, voiceStateAt } from "./voice-door.ts";

/** The tools' switches, a value per thing. */
const Switches = pixiPlugin.thingValue(PixiToolsKind, "switches", switchesValue(PIXI_SWITCHES));

/** What is kept of a creature. */
type Kept = Static<typeof KEPT>;
const KEPT = obj({
	...SETUP,
	speaks: bool(),
	key: KeyLetter,
	looks: bool(),
	unread: Unread,
	personality: KeptPersonality,
	folders: arr(FolderOn),
	out: bool(),
	where: Whereabouts,
	wears: Wears,
	before: arr(Wears),
	owner: str(),
});

/** What came later than the first version, as a new creature has it. */
const NEWER = { speaks: false, key: "M", looks: true, unread: [...UNREAD], personality: FRESH, folders: [] };

/**
 * Whether a creature is out, where he is, how he looks, how he looked before (the last one last) and whose he is
 * (the person who made him; made by nobody's hand, he himself). Made, he comes out at once.
 */
const State = pixiPlugin.thingValue(CreatureKind, "state", {
	version: 7,
	schema: KEPT,
	empty: {
		...NEWER,
		size: 1,
		talk: "normal",
		out: true,
		where: { kind: "coming", machine: "", why: "" },
		wears: FIRST,
		before: [],
		owner: "",
	},
	// Version 1 had no voice, version 2 no key; version 3 kept what was on; version 4 did not look at windows;
	// until version 5 how he talks was his look's, and what people told him about it a change of the look; version 6 knew no folders.
	migrate: (old) => {
		const { conversing: _, ...kept } = old as Omit<Kept, keyof typeof NEWER> & { readonly conversing?: unknown };
		return { ...NEWER, personality: inherited(kept.wears.changes), ...kept };
	},
});

/** How many looks from before are kept. */
const BEFORE_MAX = 20;

/** On how many computers he remembers his session's folder. */
const FOLDERS_MAX = 20;

/** How long the words on how he speaks may be. */
const SPEAKS_MAX = 600;

/** How long what is changed on a look may be, as JSON. */
const CHANGES_MAX = 32 * 1024;

export default defineFacet((host) => {
	serveToolSwitches(host, PixiToolsKind, PIXI_SWITCHES, Switches);
	serveSelections(host, [Creatures]);
	serveSaved(host);
	serveDesktops(host);
	const door = findDoor(host);
	const keeper = serveKeeper(host, door);

	thingServer(host, CreatureKind, {
		values: [State],
		implement: ({ thing, workspace, self }) => {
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
				size: () => self.derive([state.value], ([now]) => now.size),
				talk: () => self.derive([state.value], ([now]) => now.talk),
				setUp: ({ size, talk }, ctx) =>
					state.update((now) => ({ ...now, size: size ?? now.size, talk: talk ?? now.talk }), ctx),
				speaks: () => self.derive([state.value], ([now]) => now.speaks),
				setSpeaks: ({ speaks }, ctx) => state.update((now) => ({ ...now, speaks }), ctx),
				voiceState: async (_args, ctx) => ({ state: await voiceStateAt(door(), workspace, ctx) }),
				key: () => self.derive([state.value], ([now]) => now.key),
				looks: () => self.derive([state.value], ([now]) => now.looks),
				unread: () => self.derive([state.value], ([now]) => now.unread),
				setLooks: ({ looks, unread }, ctx) =>
					state.update((now) => ({ ...now, looks: looks ?? now.looks, unread: unread ?? now.unread }), ctx),
				folders: () => self.derive([state.value], ([now]) => now.folders),
				personality: () => self.derive([state.value], ([now]) => told(now.personality)),
				setPersonality: async ({ text, from }, ctx) => {
					// Looked at in the update itself: two may write at once.
					let isStale = false;
					await state.update((now) => {
						isStale = from !== undefined && from !== told(now.personality).text;
						return isStale ? now : { ...now, personality: rewritten(now.personality, text ?? null) };
					}, ctx);
					return { isChanged: !isStale, text: told(state.value.value.personality).text };
				},
				backPersonality: async (_args, ctx) => {
					await state.update((now) => {
						const personality = undone(now.personality);
						if (personality === undefined) throw invalid("args", "he has talked like this from the start");
						return { ...now, personality };
					}, ctx);
					return { isChanged: true, text: told(state.value.value.personality).text };
				},
				setKey: ({ key }, ctx) => state.update((now) => ({ ...now, key }), ctx),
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
					const named = { ...wears, changes: { ...wears.changes, name } };
					await store.save({ owner: owner(), name, wears: named }, ctx);
					// What he has on is called that from now on.
					return state.update((now) => ({ ...now, wears: named }), ctx);
				},
				forget: async ({ name }, ctx) => {
					const known = (await savedNow(ctx)).map((look) => look.name);
					const found = known.find((one) => one.toLowerCase() === name.toLowerCase());
					if (found === undefined)
						throw invalid("args", `no look is saved as "${name}"; there are ${known.join(", ") || "none"}`);
					return store.forget({ owner: owner(), name: found }, ctx);
				},
			};
		},
		making: async ({ thing, workspace, input, by }, ctx) => {
			const { kind } = await ctx.get(WorkspaceKindOf, { workspace });
			if ((await until(kind, (now) => now !== undefined, ctx)) !== SessionWorkspace.name)
				throw invalid("args", `${NAME} belongs in a session`, { message: messages.message("notASession") });
			const owner = by.kind === "person" ? by.person : await ownerIn(workspace, by, thing, ctx);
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
			worksIn: (place, ctx) =>
				state.update((now) => {
					const last = now.folders.at(-1);
					if (last?.machine === place.machine && last.folder === place.folder) return now;
					const others = now.folders.filter(({ machine }) => machine !== place.machine);
					return { ...now, folders: [...others, place].slice(-FOLDERS_MAX) };
				}, ctx),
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
	if (String(whole?.speaks ?? "").length > SPEAKS_MAX)
		throw invalid("args", `speaks: say it in ${SPEAKS_MAX} characters, it is read before every answer`);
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

/**
 * Whose a creature is that no person made by hand: the person's who made its session, or, where an agent made that too, whose
 * the agent's own creature is, else the person's who made the agent's session; at last its own.
 */
async function ownerIn(workspace: WorkspaceId, by: Source, thing: CreatureId, ctx: Ctx<PiRoamPrincipal>) {
	const maker = await makerOf(workspace, ctx);
	if (maker !== undefined || by.kind !== "agent") return maker ?? thing;
	const own = await creatureOf(by.session, ctx);
	if (own !== undefined) return (await ctx.get(CreatureState, { creature: own })).owner({}, ctx);
	return (await makerOf(placeOf(by.session), ctx)) ?? thing;
}

/** The person who made `workspace`: they got their role there as its maker. */
async function makerOf(workspace: WorkspaceId, ctx: Ctx<PiRoamPrincipal>) {
	const held = await ctx.get(ShareList, { workspace, thing: "" as ThingId });
	const { rows } = await until(held.list, (list) => list.rows.length > 0, ctx);
	const here = (as: string) =>
		rows.find(({ rowHere, party, by }) => rowHere && party.kind === "person" && by.kind === "system" && by.as === as);
	// An owner of the Pi is shown as that; the row they have right there too is the maker's.
	const row = here("maker") ?? here("owner");
	return row?.party.kind === "person" ? row.party.person : undefined;
}

/** Session `session` as the workspace it is, by the same id. */
const placeOf = (session: SessionId): WorkspaceId => session as unknown as WorkspaceId;
