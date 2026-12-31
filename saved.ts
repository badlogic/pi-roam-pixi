// The looks saved under a name. They belong to whose Pixi it is, so all of that person's Pixis are offered them.

import {
	arr,
	eq,
	type FacetHost,
	json,
	method,
	nul,
	obj,
	type PiRoamPrincipal,
	queries,
	query,
	str,
} from "@earendil-works/pi-roam/v1";
import { SavedLook, Wears } from "./looks.ts";
import { pixiPlugin } from "./plugin.ts";

/** How many a person may save. */
export const SAVED_MAX = 40;

const ofOwner = (owner: string) => query(Rows).where((row) => eq(row.owner, owner));

/** One row per saved look. `owner`: the person whose it is; for a Pixi no person made, that Pixi. */
const Rows = pixiPlugin.table("saved", {
	version: 1,
	columns: { owner: str(), name: str(), wears: json(Wears, { version: 1 }) },
	key: ["owner", "name"],
});

/** The saved looks, for the kind that offers them. */
export const SavedLooks = pixiPlugin.local("saved-looks", {
	version: 1,
	params: {},
	members: {
		/** An owner's, followed, and as they are now. */
		looks: queries(SavedLook, { of: obj({ owner: str() }) }),
		all: method(obj({ owner: str() }), arr(SavedLook)),
		save: method(obj({ owner: str(), name: str(), wears: Wears }), nul()),
		forget: method(obj({ owner: str(), name: str() }), nul()),
	},
});

/** Serves `SavedLooks` on `host`. */
export function serveSaved(host: FacetHost<PiRoamPrincipal>): void {
	host.serve(SavedLooks, (_params, self) => {
		const rows = self.table(Rows);
		return {
			looks: self.queries(
				rows,
				{ map: ({ name, wears }) => ({ name, wears }), reads: ["name", "wears"] },
				{ of: ({ owner }: { owner: string }) => ofOwner(owner) },
			),
			all: ({ owner }, ctx) =>
				self.tx(async (tx) => {
					const { items } = await tx.page(rows, ofOwner(owner), SAVED_MAX);
					return items.map(({ name, wears }) => ({ name, wears }));
				}, ctx),
			save: (row, ctx) =>
				self.tx(async (tx) => {
					tx.put(rows, row);
					return null;
				}, ctx),
			forget: (key, ctx) =>
				self.tx(async (tx) => {
					tx.delete(rows, key);
					return null;
				}, ctx),
		};
	});
}
