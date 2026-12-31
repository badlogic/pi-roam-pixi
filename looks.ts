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

/** What he wears: a ready look by name, and what was changed on it. */
export const Wears = obj({ look: str({ min: 1, max: 60 }), changes: map(Json) });

/** What he wears (see `Wears`). */
export type Wears = Static<typeof Wears>;

/** A look saved under a name. */
export const SavedLook = obj({ name: str(), wears: Wears });

/** A look saved under a name (see `SavedLook`). */
export type SavedLook = Static<typeof SavedLook>;

/**
 * A change of his look: with `look` from a ready or a saved one (without its case), else from what he has on; `change` is
 * laid over that.
 */
export const LOOK_CHANGE = { look: opt(str({ min: 1, max: 60 })), change: opt(map(Json)) };
export const LookChange = obj(LOOK_CHANGE);

/** A change of his look (see `LookChange`). */
export type LookChange = Static<typeof LookChange>;

/** What he wears after `change`; throws with the names there are where there is no such look. */
export function changed(wears: Wears, { look, change }: LookChange, saved: readonly SavedLook[]): Wears {
	const named = (name: string) => name.toLowerCase() === look?.toLowerCase();
	const ready = [...READY.keys()].find(named);
	const own = saved.find(({ name }) => named(name));
	if (look !== undefined && ready === undefined && own === undefined)
		throw new Error(
			`there is no look "${look}"; there are ${[...READY.keys(), ...saved.map(({ name }) => name)].join(", ")}`,
		);
	// A saved one first: whoever saved it under a ready one's name means it.
	const from = own?.wears ?? (ready === undefined ? wears : { look: ready, changes: {} });
	// Group on group, so what comes out is one.
	return { look: from.look, changes: lay(from.changes, change ?? {}) as Wears["changes"] };
}

/** The look he comes with. */
export const FIRST: Wears = { look: "buddy", changes: {} };

/** `wears` as his program takes it, `undefined` where no ready look has that name. */
export function finished({ look, changes }: Wears): LookData | undefined {
	const ready = READY.get(look);
	return ready && [ready, changes].reduce<LookData>((whole, change) => lay(whole, change) as LookData, base);
}

/** Lays `change` over `base`: a group is changed part by part, `null` takes away, anything else replaces. */
export function lay(base: unknown, change: unknown): unknown {
	if (!isGroup(base) || !isGroup(change)) return change;
	const whole: Record<string, unknown> = { ...base };
	for (const [key, value] of Object.entries(change)) whole[key] = lay(whole[key], value);
	return whole;
}

const isGroup = (value: unknown): value is LookData =>
	typeof value === "object" && value !== null && !Array.isArray(value);
