// A session with a Pixi of its own, wherever a person asks for a new one: New's ⋯ and its sheet (as the make form of his kind), a
// place's menu in the sidebar and the command menu (a sheet of this file). An ordinary session with what a new one gets there, and
// him in it; where a new one would work on a computer without a desktop, on the Mac or Windows PC there is, asked for by name when
// there are several. In a session he is put there. Else it asks nothing, starts at once and shows only what goes wrong.

import { Button, Stack } from "@earendil-works/elanor-react";
import type { Context, WorkspaceId } from "@earendil-works/pi-roam/v1";
import { CodingApp } from "@earendil-works/pi-roam/v1/coding";
import { type MachineId, Machines } from "@earendil-works/pi-roam/v1/environments";
import { SessionWorkspace } from "@earendil-works/pi-roam/v1/sessions";
import {
	ChoiceRow,
	type Command,
	ComputerIcon,
	ErrorLine,
	type MakeProps,
	NotAvailable,
	RowHeading,
	RowList,
	RowNote,
	SheetFrame,
	SmartToyIcon,
	useAction,
	useCommand,
	useHeld,
	useLinks,
	useMakeIn,
	useMessages,
	usePageView,
	useWorkspace,
} from "@earendil-works/pi-roam/v1/web";
import { useDialog } from "@earendil-works/pi-roam/v1/web/kit";
import { useEffect, useEffectEvent, useRef, useState, useSyncExternalStore } from "react";
import { CreatureKind } from "./contract.ts";
import { type Desktop, mayWork, placeOn, whereTo } from "./desktop-choice.ts";
import type { LookChange } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { Desktops } from "./own.ts";
import { madeTogether } from "./pixi-session.ts";
import { pixiPlugin } from "./plugin.ts";

/** New Pixi session, in the command menu. */
export const NewSession: Command = {
	id: pixiPlugin.id("new-session"),
	title: messages.message("newSession"),
	icon: SmartToyIcon,
};

/** Where a new one was asked for last, one per page: a menu's item is no component, so it asks here and the hold does it. */
export class SessionAsks {
	#asked: WorkspaceId | undefined;
	readonly #listeners = new Set<() => void>();

	readonly ask = (place: WorkspaceId | undefined): void => {
		this.#asked = place;
		for (const changed of this.#listeners) changed();
	};

	readonly now = (): WorkspaceId | undefined => this.#asked;

	readonly subscribe = (changed: () => void): (() => void) => {
		this.#listeners.add(changed);
		return () => this.#listeners.delete(changed);
	};
}

/** The page's hold: the command, and the sheet while one is asked for. */
export function NewSessionHold({ asks }: { readonly asks: SessionAsks }) {
	const asked = useSyncExternalStore(asks.subscribe, asks.now);
	const here = useHere();
	useCommand(NewSession, here === undefined ? undefined : () => asks.ask(here));
	return asked === undefined ? null : <NewSheet onClose={() => asks.ask(undefined)} place={asked} />;
}

function NewSheet({ place, onClose }: { readonly place: WorkspaceId; readonly onClose: () => void }) {
	const { t } = useMessages(messages);
	const { sheet, open } = useDialog(onClose);
	if (!open) return null;
	return (
		<SheetFrame onClose={sheet.close} title={t("newSession")}>
			<Making place={place} />
		</SheetFrame>
	);
}

/** His kind's make form: it makes by itself, so the sheet's own Make has nothing to do. */
export function PixiMake({ workspace, onState }: MakeProps<LookChange>) {
	const { t } = useMessages(messages);
	const [isAsking, setAsking] = useState(false);
	const tell = useEffectEvent(onState);
	useEffect(() => tell(isAsking ? { kind: "missing", line: t("chooseOne") } : { kind: "waiting" }), [isAsking, t]);
	return <Making onAsk={() => setAsking(true)} place={workspace} />;
}

const INFO = ["info"] as const;
const MACHINES = ["machines"] as const;
const SYSTEMS = { macos: "Mac", windows: "Windows", linux: "Linux" } as const;

/** Whether a hold has its answer; one refused or failed stops nobody: the session is then made as any other. */
const isSettled = ({ kind }: { readonly kind: string }) => kind !== "loading";

/** Makes him at `place` and shows him: with a session of his own, or in the session `place` is. */
function Making({ place, onAsk }: { readonly place: WorkspaceId; readonly onAsk?: () => void }) {
	const { t } = useMessages(messages);
	const held = useWorkspace(place, INFO);
	const isInSession = held.kind === "ready" && held.held.data.info.kind === SessionWorkspace.name;
	// A session has its machine already.
	const asks = held.kind === "ready" && !isInSession ? { workspace: place } : undefined;
	const machines = useHeld(Machines, asks, MACHINES);
	const desktops = useHeld(Desktops, asks, []);
	const makeIn = useMakeIn();
	const links = useLinks();
	const action = useAction();
	// Closed meanwhile, what was made stays, but nobody is taken there.
	const isShown = useRef(true);
	const isBegun = useRef(false);
	useEffect(() => {
		isShown.current = true;
		return () => {
			isShown.current = false;
		};
	}, []);
	/** Those to choose from, once somebody has to; nothing is made before. */
	const [choices, setChoices] = useState<readonly Desktop[]>();
	/** Makes both; `machine`: where, instead of where a new session works anyway. */
	const makeOn = async (ctx: Context, machine?: MachineId) => {
		if (held.kind !== "ready") return;
		const { data, can } = held.held;
		const inIt = (workspace: WorkspaceId) => makeIn(workspace, CreatureKind, { name: NAME, input: {} }, ctx);
		let session = place;
		let pixi: string;
		if (data.info.kind === SessionWorkspace.name) pixi = (await inIt(place)).thing;
		else {
			const { make: may, move } = can;
			if (may === undefined) throw new Error(t("notHere"));
			const input = machine === undefined ? {} : { location: placeOn(machine) };
			({ session, pixi } = await madeTogether<WorkspaceId, string>({
				session: async () =>
					(await may.makeWorkspace({ kind: SessionWorkspace.name, name: NAME, input }, ctx)).workspace,
				pixi: async (workspace) => (await inIt(workspace)).thing,
				remove: async (workspace) => {
					if (move === undefined) throw new Error("not allowed");
					await move.removeWorkspace({ workspace }, ctx);
				},
			}));
		}
		// The chat with him beside it.
		const piece = ["~thing", pixi];
		if (isShown.current)
			links.open({ kind: "workspace", workspace: session }, { kind: "app", app: CodingApp, piece });
	};
	const start = () =>
		action.run(async (ctx) => {
			if (isInSession || machines.kind !== "ready" || desktops.kind !== "ready") return makeOn(ctx);
			const { rows } = machines.held.data.machines;
			const looked = await desktops.held.plain.look(
				{ machines: rows.filter(mayWork).map((row) => row.machine) },
				ctx,
			);
			// Closed while it looked: nothing was made, and nothing is.
			if (!isShown.current) return;
			const where = whereTo(rows, looked);
			switch (where.kind) {
				case "usual":
					return makeOn(ctx);
				case "one":
					return makeOn(ctx, where.desktop.machine);
				case "ask":
					onAsk?.();
					return setChoices(where.desktops);
				case "none":
					throw new Error(t("noDesktops"));
			}
		});
	const begin = useEffectEvent(start);
	const isReady = isInSession || (held.kind === "ready" && isSettled(machines) && isSettled(desktops));
	useEffect(() => {
		// Once, also where React runs an effect twice.
		if (!isReady || isBegun.current) return;
		isBegun.current = true;
		void begin();
	}, [isReady]);
	if (held.kind === "unavailable") return <NotAvailable />;
	if (choices !== undefined)
		return (
			<div data-pixi-machines="">
				<RowHeading>{t("whichMachine")}</RowHeading>
				<RowList>
					{choices.map(({ machine, name, system, isOffline }) => (
						<ChoiceRow
							data={{ "data-pixi-machine": machine }}
							description={isOffline ? `${SYSTEMS[system]} · ${t("offline")}` : SYSTEMS[system]}
							disabled={action.pending || isOffline}
							Icon={ComputerIcon}
							key={machine}
							name={name}
							onChoose={() => action.run((ctx) => makeOn(ctx, machine))}
						/>
					))}
				</RowList>
				{choices.every(({ isOffline }) => isOffline) ? (
					<Stack gap="small">
						<RowNote>{t("allOffline")}</RowNote>
						<Button onClick={() => void start()} pending={action.pending}>
							{t("again")}
						</Button>
					</Stack>
				) : null}
				<ErrorLine text={action.error} />
			</div>
		);
	const error = held.kind === "failed" ? held.error : action.error;
	return (
		<Stack data-pixi-making="" gap="small">
			{error === undefined ? <RowNote>{t("making")}</RowNote> : <ErrorLine text={error} />}
			{action.error === undefined ? null : (
				<Button onClick={() => void start()} pending={action.pending}>
					{t("again")}
				</Button>
			)}
		</Stack>
	);
}

/** The nearest place on the page a session can be made in. */
function useHere(): WorkspaceId | undefined {
	const page = usePageView();
	if (page.kind !== "app" && page.kind !== "target") return undefined;
	return page.path.findLast(({ kind }) => kind !== SessionWorkspace.name)?.workspace;
}
