// Where a new Pixi session works: where every new session would, unless he could not be seen there. Then the one Mac or Windows PC
// there is, or the one somebody chooses. One rule for people and agents.

import type { Static } from "@earendil-works/pi-roam/v1";
import type { MachineId, MachineRow } from "@earendil-works/pi-roam/v1/environments";
import type { Looked } from "./own.ts";

/** A computer he can be seen on. */
export type Desktop = {
	readonly machine: MachineId;
	readonly name: string;
	readonly system: "macos" | "windows" | "linux";
	readonly isOffline: boolean;
};

/**
 * Where he goes: `usual`; to the `one` there is; `ask`: somebody chooses, or sees that the only one is off (a session begins with
 * a folder on its machine, so none can be made on one that doesn't answer); or there is `none`.
 */
export type Where =
	| { readonly kind: "usual" }
	| { readonly kind: "one"; readonly desktop: Desktop }
	| { readonly kind: "ask"; readonly desktops: readonly Desktop[] }
	| { readonly kind: "none" };

/** Decides over the machines of a place (`rows`) and what the server found out about them. */
export function whereTo(rows: readonly Static<typeof MachineRow>[], { usual, systems }: Static<typeof Looked>): Where {
	// One nobody could look at yet may well have a desktop: Pi says itself when it can't be reached.
	if (usual !== "none") return { kind: "usual" };
	const desktops = desktopsOf(rows, { systems });
	const [first, ...others] = desktops;
	if (first === undefined) return { kind: "none" };
	return others.length === 0 && !first.isOffline ? { kind: "one", desktop: first } : { kind: "ask", desktops };
}

/** The computers among `rows` he can be seen on. */
export function desktopsOf(
	rows: readonly Static<typeof MachineRow>[],
	{ systems }: Pick<Static<typeof Looked>, "systems">,
): Desktop[] {
	return rows.filter(mayWork).flatMap(({ machine, name }) => {
		const found = systems.find((one) => one.machine === machine);
		if (found === undefined || found.system === "none" || found.system === "unknown") return [];
		return [{ machine, name, system: found.system, isOffline: found.isOffline }];
	});
}

/** Whether whoever makes the session may use that machine and its own agent may work there. */
export const mayWork = ({ access, agentsWork }: Static<typeof MachineRow>): boolean => access === "use" && agentsWork;

/** A new session's place on `machine`: an empty folder of its own, as he needs none in particular. */
export const placeOn = (machine: MachineId) => ({ kind: "scratch", machine }) as const;
