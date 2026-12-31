// A session with a Pixi of its own, from the menus of the coding app's rail and the command menu: an ordinary session made with
// what a new one gets there, and him in it. A menu's item is no component, so it asks here and the page's hold does it.

import type { WorkspaceId } from "@earendil-works/pi-roam/v1";
import { CodingApp } from "@earendil-works/pi-roam/v1/coding";
import { SessionWorkspace } from "@earendil-works/pi-roam/v1/sessions";
import {
	type Command,
	SmartToyIcon,
	useAction,
	useCommand,
	useLinks,
	useMakeIn,
	usePageView,
	useWorkspace,
} from "@earendil-works/pi-roam/v1/web";
import { useEffect, useEffectEvent, useSyncExternalStore } from "react";
import { CreatureKind } from "./contract.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { madeTogether } from "./pixi-session.ts";
import { pixiPlugin } from "./plugin.ts";

/** New Pixi session, in the command menu. */
export const NewSession: Command = {
	id: pixiPlugin.id("new-session"),
	title: messages.message("newSession"),
	icon: SmartToyIcon,
};

/** A session asked for: where, and who waits for it. */
type Asked = {
	readonly place: WorkspaceId;
	readonly made: () => void;
	readonly refused: (error: Error) => void;
};

/** What was asked for last, one per page. */
export class SessionAsks {
	#asked: Asked | undefined;
	readonly #listeners = new Set<() => void>();

	/** Resolves once the session is there and shown; rejects with why it can't be. */
	readonly ask = (place: WorkspaceId): Promise<void> =>
		new Promise((made, refused) => {
			this.#asked = { place, made, refused };
			for (const changed of this.#listeners) changed();
		});

	readonly now = (): Asked | undefined => this.#asked;

	readonly subscribe = (changed: () => void): (() => void) => {
		this.#listeners.add(changed);
		return () => this.#listeners.delete(changed);
	};
}

/** Makes what is asked for (see the file's head). */
export function NewSessionHold({ asks }: { readonly asks: SessionAsks }) {
	const asked = useSyncExternalStore(asks.subscribe, asks.now);
	const here = useHere();
	useCommand(NewSession, here === undefined ? undefined : () => void asks.ask(here).catch(() => {}));
	const place = useWorkspace(asked?.place, []);
	const makeIn = useMakeIn();
	const links = useLinks();
	const action = useAction();
	const make = useEffectEvent(async ({ made, refused }: Asked) => {
		const may = place.kind === "ready" ? place.held.can.make : undefined;
		const move = place.kind === "ready" ? place.held.can.move : undefined;
		if (may === undefined) return refused(new Error("no session can be made here"));
		const result = await action.overlap(async (ctx) => {
			const { session, pixi } = await madeTogether({
				session: async () =>
					(await may.makeWorkspace({ kind: SessionWorkspace.name, name: NAME, input: {} }, ctx)).workspace,
				pixi: async (workspace) => (await makeIn(workspace, CreatureKind, { name: NAME, input: {} }, ctx)).thing,
				remove: async (workspace) => {
					if (move === undefined) throw new Error("not allowed");
					await move.removeWorkspace({ workspace }, ctx);
				},
			});
			// The chat with him beside it.
			const piece = ["~thing", pixi];
			links.open({ kind: "workspace", workspace: session }, { kind: "app", app: CodingApp, piece });
		});
		if (result.kind === "failed") refused(new Error(result.error));
		else made();
	});
	const isKnown = place.kind === "ready" || place.kind === "failed" || place.kind === "unavailable";
	useEffect(() => {
		if (asked !== undefined && isKnown) void make(asked);
	}, [asked, isKnown]);
	return null;
}

/** The nearest place on the page a session can be made in. */
function useHere(): WorkspaceId | undefined {
	const page = usePageView();
	if (page.kind !== "app" && page.kind !== "target") return undefined;
	return page.path.findLast(({ kind }) => kind !== SessionWorkspace.name)?.workspace;
}
