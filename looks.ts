// The ready looks (`looks/*.json`, `docs/looks.md`) and how one a person changed is put together. A look is data: what differs
// from the one it is laid over. His program checks a finished one and draws it (`body/src/look.rs`, whose `lay` this follows).

import { type JsonValue, map, obj, type Schema, type Static, str, unknown } from "@earendil-works/pi-roam/v1";
import base from "./looks/base.json" with { type: "json" };
import buddy from "./looks/buddy.json" with { type: "json" };
import mochi from "./looks/mochi.json" with { type: "json" };
import monday from "./looks/monday.json" with { type: "json" };
import noodle from "./looks/noodle.json" with { type: "json" };
import peep from "./looks/peep.json" with { type: "json" };

/** A look or a part of one, as JSON. */
export type LookData = Readonly<Record<string, unknown>>;

/** The ready looks by name, the first for whoever chose none. */
export const READY: ReadonlyMap<string, LookData> = new Map<string, LookData>([
	["buddy", buddy],
	["peep", peep],
	["mochi", mochi],
	["monday", monday],
	["noodle", noodle],
]);

// What comes over the wire and out of the store is JSON.
const Json = unknown() as Schema<JsonValue>;

/** What he wears: a ready look by name, and what was changed on it. */
export const Wears = obj({ look: str({ min: 1, max: 60 }), changes: map(Json) });

/** What he wears (see `Wears`). */
export type Wears = Static<typeof Wears>;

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
