// The ready looks (`looks/*.json`, `docs/looks.md`) and how one a person changed is put together. A look is data: what differs
// from the one it is laid over. His program checks a finished one and draws it (`body/src/look.rs`, whose `lay` this follows).

import { type JsonValue, map, obj, opt, type Schema, type Static, str, unknown } from "@earendil-works/pi-roam/v1";
import base from "./looks/base.json" with { type: "json" };
import buddy from "./looks/buddy.json" with { type: "json" };
import buff from "./looks/buff.json" with { type: "json" };
import chomp from "./looks/chomp.json" with { type: "json" };
import drama from "./looks/drama.json" with { type: "json" };
import jitters from "./looks/jitters.json" with { type: "json" };
import mochi from "./looks/mochi.json" with { type: "json" };
import monday from "./looks/monday.json" with { type: "json" };
import noodle from "./looks/noodle.json" with { type: "json" };
import peep from "./looks/peep.json" with { type: "json" };
import trio from "./looks/trio.json" with { type: "json" };
import whiskers from "./looks/whiskers.json" with { type: "json" };

/** A look or a part of one, as JSON. */
export type LookData = Readonly<Record<string, unknown>>;

/** The ready looks by name, the first for whoever chose none. */
export const READY: ReadonlyMap<string, LookData> = new Map<string, LookData>([
	["buddy", buddy],
	["peep", peep],
	["mochi", mochi],
	["monday", monday],
	["noodle", noodle],
	["chomp", chomp],
	["trio", trio],
	["jitters", jitters],
	["buff", buff],
	["whiskers", whiskers],
	["drama", drama],
]);

// What comes over the wire and out of the store is JSON.
export const Json = unknown() as Schema<JsonValue>;

/** The name of a look. */
const Name = str({ min: 1, max: 60 });

/** What he can have from another ready look, whole and in every mood: his eyes, his hands, everything else on him. */
export const SWAPS = ["eyes", "hands", "extras"] as const;

/** One of them. */
export type Swap = (typeof SWAPS)[number];

/** What he wears: a ready look by name, what he has from others, and what was changed on it all. */
export const Wears = obj({ look: Name, eyes: opt(Name), hands: opt(Name), extras: opt(Name), changes: map(Json) });

/** What he wears (see `Wears`). */
export type Wears = Static<typeof Wears>;

/** A look saved under a name. */
export const SavedLook = obj({ name: str(), wears: Wears });

/** A look saved under a name (see `SavedLook`). */
export type SavedLook = Static<typeof SavedLook>;

/**
 * A change of his look: with `look` from a ready or a saved one (without its case), else from what he has on; `eyes`, `hands`
 * and `extras` put on another ready look's; `change` is laid over that.
 */
export const LOOK_CHANGE = {
	look: opt(Name),
	eyes: opt(Name),
	hands: opt(Name),
	extras: opt(Name),
	change: opt(map(Json)),
};
export const LookChange = obj(LOOK_CHANGE);

/** A change of his look (see `LookChange`). */
export type LookChange = Static<typeof LookChange>;

/** What he wears after `change`; throws with the names there are where there is no such look. */
export function changed(wears: Wears, { look, change, ...swaps }: LookChange, saved: readonly SavedLook[]): Wears {
	const among = (name: string, names: readonly string[]) => {
		const found = names.find((known) => known.toLowerCase() === name.toLowerCase());
		if (found === undefined) throw new Error(`there is no look "${name}"; there are ${names.join(", ")}`);
		return found;
	};
	const ready = [...READY.keys()];
	let from = wears;
	if (look !== undefined) {
		// A saved one first: whoever saved it under a ready one's name means it.
		const name = among(look, [...saved.map(({ name }) => name), ...ready]);
		from = saved.find((one) => one.name === name)?.wears ?? { look: name, changes: {} };
	}
	const taken = SWAPS.flatMap((swap) => {
		const name = swaps[swap] === undefined ? from[swap] : among(swaps[swap], ready);
		return name === undefined || name === from.look ? [] : [[swap, name] as const];
	});
	// Group on group, so what comes out is one.
	const changes = lay(from.changes, change ?? {}) as Wears["changes"];
	return { look: from.look, ...Object.fromEntries(taken), changes };
}

/** The look he comes with. */
export const FIRST: Wears = { look: "buddy", changes: {} };

/** `wears` as his program takes it, `undefined` where a look it names isn't there. */
export function finished({ look, changes, ...swaps }: Wears): LookData | undefined {
	let whole = wholeOf(look);
	for (const swap of SWAPS) {
		if (swaps[swap] === undefined || whole === undefined) continue;
		const from = wholeOf(swaps[swap]);
		whole = from && swapped(whole, swap, from);
	}
	return whole && (lay(whole, changes) as LookData);
}

/** A ready look over what lies under all. */
const wholeOf = (name: string): LookData | undefined => {
	const look = READY.get(name);
	return look && (lay(base, look) as LookData);
};

/** The groups of a look whose parts are eyes, hands or neither. */
const GROUPS = { eyes: "eyes", brows: "eyes", hands: "hands", solids: undefined } as const;

/** `look` with the eyes, hands or extras of `from` in place of its own, in every mood. */
function swapped(look: LookData, swap: Swap, from: LookData): LookData {
	/** What of `part` belongs to `swap`, or all but that; in a mood a solid is what it is without one. */
	const pick = (part: LookData, whole: LookData, wanted: boolean): Record<string, unknown> => {
		const out: Record<string, unknown> = {};
		for (const [group, belongs] of Object.entries(GROUPS)) {
			const parts = groupOf(part, group);
			const own = Object.entries(parts).filter(
				([id, value]) => ((belongs ?? kindOf(value, groupOf(whole, group)[id])) === swap) === wanted,
			);
			if (own.length > 0) out[group] = Object.fromEntries(own);
		}
		return out;
	};
	const others = (part: LookData) => Object.entries(part).filter(([group]) => !(group in GROUPS) && group !== "when");
	/** One moment of `look` with that of `from` in it. */
	const both = (mine: LookData, theirs: LookData) =>
		lay(
			{ ...Object.fromEntries(others(mine)), ...pick(mine, look, false) },
			inOwnColours(pick(theirs, from, true), from),
		) as LookData;
	const moods = new Set([look, from].flatMap((one) => Object.keys(groupOf(one, "when"))));
	const moment = (mood: string) => {
		const [mine, theirs] = [look, from].map((one) => groupOf(groupOf(one, "when"), mood));
		// He hangs from the hand somebody holds him by, and leans to its side: that goes with the hands.
		const hangs = mood === "held" && swap === "hands" ? { hold: groupOf(theirs!, "hold") } : {};
		return both({ ...mine, ...hangs }, theirs!);
	};
	const when = Object.fromEntries([...moods].map((mood) => [mood, moment(mood)]));
	/** A beat of his thinking: what he took from another does there what it does in the other's beat of that name, else what `*` says. */
	const beat = (name: string, mine: LookData): LookData => {
		const [change, theirs] = [mine, groupOf(groupOf(from, "thinks"), name)].map((one) => groupOf(one, "change"));
		const every = Object.fromEntries(
			Object.entries(GROUPS)
				.filter(([group, belongs]) => belongs === swap && "*" in groupOf(change!, group))
				.map(([group]) => [group, { "*": groupOf(change!, group)["*"] }]),
		);
		return { ...mine, change: lay(every, both(change!, theirs!)) };
	};
	const thinks = Object.fromEntries(
		Object.entries(groupOf(look, "thinks")).map(([name, mine]) => [name, isGroup(mine) ? beat(name, mine) : mine]),
	);
	// What he does on the side goes with the hands; his face as it ends is a moment as a mood is.
	const [side, other] = [look, from].map((one) => groupOf(one, "aside"));
	const ends = Object.fromEntries(
		["done", "failed"].map((end) => [end, both(groupOf(side!, end), groupOf(other!, end))]),
	);
	const aside = { ...(swap === "hands" ? other : side), ...ends };
	return { ...both(look, from), when, thinks, aside };
}

const groupOf = (look: LookData, name: string): LookData => (isGroup(look[name]) ? look[name] : {});

/** Whose a solid is: what it says itself, or what it is on. */
function kindOf(solid: unknown, whole: unknown): Swap {
	const [here, there] = [solid, whole].map((one) => (isGroup(one) ? one : {}));
	const part = here?.part ?? there?.part;
	if (part === "eyes" || part === "hands") return part;
	const on = String(here?.on ?? there?.on ?? "");
	return on.endsWith(" eye") ? "eyes" : on.endsWith(" hand") ? "hands" : "extras";
}

/** `parts` of `look`, with the colours only that look has written out: another one doesn't know them. */
function inOwnColours(parts: unknown, look: LookData): unknown {
	const own = groupOf(look, "colours");
	const shared: LookData = base.colours;
	const written = (key: string, value: unknown): unknown =>
		COLOURED.has(key) && typeof value === "string" && own[value] !== shared[value]
			? (own[value] ?? value)
			: inOwnColours(value, look);
	return isGroup(parts)
		? Object.fromEntries(Object.entries(parts).map(([key, value]) => [key, written(key, value)]))
		: parts;
}

/** The fields that name a colour. */
const COLOURED = new Set(["colour", "arm", "white", "ink", "lid"]);

/** Lays `change` over `base`: a group is changed part by part, `null` takes away, anything else replaces. */
export function lay(base: unknown, change: unknown): unknown {
	if (!isGroup(base) || !isGroup(change)) return change;
	const whole: Record<string, unknown> = { ...base };
	for (const [key, value] of Object.entries(change)) whole[key] = lay(whole[key], value);
	return whole;
}

const isGroup = (value: unknown): value is LookData =>
	typeof value === "object" && value !== null && !Array.isArray(value);
