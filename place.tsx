// Where he is: one quiet line under him. Behind it the computers he could be on, for whoever may move the session: he lives where it
// works, so choosing one moves it there, into the folder it last had on it. Below them what one seldom needs: restarting him, hiding him.

import { Button } from "@earendil-works/elanor-react";
import type { SessionId, WorkspaceId } from "@earendil-works/pi-roam/v1";
import type { MachineId } from "@earendil-works/pi-roam/v1/environments";
import { Files } from "@earendil-works/pi-roam/v1/files";
import {
	CheckIcon,
	ErrorLine,
	ExpandMoreIcon,
	Menu,
	useAction,
	useHeld,
	useMessages,
	usePopup,
} from "@earendil-works/pi-roam/v1/web";
import { useMachines } from "@earendil-works/pi-roam/v1/web/environments";
import { useConversationLocation, useSessionAgent } from "@earendil-works/pi-roam/v1/web/sessions";
import { useEffect, useEffectEvent, useState } from "react";
import type { FolderOn } from "./contract.ts";
import { type Desktop, desktopsOf } from "./desktop-choice.ts";
import { messages } from "./messages.ts";
import { Desktops } from "./own.ts";
import styles from "./pixi.module.css";
import type { Held } from "./pixi-view.tsx";

const NOTHING = [] as const;
const HOME = ["home"] as const;

export function Place({ held, session }: { readonly held: Held; readonly session: SessionId }) {
	const { t } = useMessages(messages);
	const { out, where, folders } = held.data;
	const { edit } = held.can;
	const action = useAction(held);
	const popup = usePopup();
	const set = (next: boolean) => void action.overlap((ctx) => edit?.setOut({ out: next }, ctx) ?? null);
	// Lost from sight, he goes in and comes out anew: he falls in at the top of the main screen.
	const [isBringing, setBringing] = useState(false);
	const letOut = useEffectEvent(() => set(true));
	const isIn = !out && where.kind === "away";
	useEffect(() => {
		if (!isBringing || !isIn) return;
		setBringing(false);
		letOut();
	}, [isBringing, isIn]);
	const moving = useMove(session, folders, () => !out && set(true));
	const isOut = out || isBringing;
	const line =
		moving.to !== undefined
			? t("coming", moving.to.name)
			: !isOut
				? t("isIn")
				: where.kind === "here"
					? t("onMachine", where.machine)
					: where.kind === "stuck"
						? t("isStuck", where.why)
						: t("coming", where.machine);
	const data = { "data-pixi-where": out ? where.kind : "away" };
	const error = <ErrorLine text={moving.error ?? action.error} />;
	if (edit === undefined)
		return (
			<div className={styles.place}>
				<span {...data}>{line}</span>
			</div>
		);
	return (
		<div className={styles.place}>
			<Menu.Root popup={popup}>
				<Menu.Trigger
					render={<Button className={styles.quiet} hierarchy="tertiary" iconEnd={<ExpandMoreIcon />} {...data} />}
				>
					{line}
				</Menu.Trigger>
				<Menu.Portal>
					<Menu.Positioner align="center" sideOffset={4}>
						<Menu.Popup>
							{moving.move !== undefined && (
								<Computers chosen={moving.machine} onChoose={moving.move} workspace={session} />
							)}
							{isOut && where.kind !== "stuck" && (
								<Menu.Item
									data-pixi-bring=""
									onClick={() => {
										setBringing(true);
										set(false);
									}}
								>
									{t("cantSee")}
								</Menu.Item>
							)}
							<Menu.Item data-pixi-out={!isOut} onClick={() => set(!isOut)}>
								{isOut ? t("takeIn") : t("letOut")}
							</Menu.Item>
						</Menu.Popup>
					</Menu.Positioner>
				</Menu.Portal>
			</Menu.Root>
			{!isOut && moving.to === undefined && (
				<Button data-pixi-let-out="" onClick={() => set(true)} pending={action.pending}>
					{t("letOut")}
				</Button>
			)}
			{error}
		</div>
	);
}

/** The computers with a desktop here, the one he is on ticked; one that doesn't answer can't be chosen. */
function Computers(props: {
	readonly workspace: WorkspaceId;
	readonly chosen: MachineId | undefined;
	readonly onChoose: (desktop: Desktop) => void;
}) {
	const { t } = useMessages(messages);
	const { workspace, chosen, onChoose } = props;
	const machines = useMachines(workspace);
	const rows = machines.kind === "ready" ? machines.rows : undefined;
	const hold = useHeld(Desktops, { workspace }, NOTHING);
	const desktops = hold.kind === "ready" ? hold.held : undefined;
	const action = useAction(desktops);
	const [found, setFound] = useState<readonly Desktop[]>();
	const look = useEffectEvent(async () => {
		const answer = await action.overlap((ctx) =>
			desktops!.plain.look({ machines: rows!.map(({ machine }) => machine) }, ctx),
		);
		setFound(answer.kind === "done" ? desktopsOf(rows!, answer.value) : []);
	});
	const isReady = rows !== undefined && desktops !== undefined;
	useEffect(() => {
		if (isReady) void look();
	}, [isReady]);
	return (
		<>
			<Menu.Group>
				<Menu.GroupLabel className={styles.moves}>{t("moves")}</Menu.GroupLabel>
				{found === undefined && <Menu.Item disabled>{t("looking")}</Menu.Item>}
				{found?.map((desktop) => (
					<Menu.Item
						aria-checked={desktop.machine === chosen}
						data-pixi-computer={desktop.name}
						disabled={desktop.isOffline}
						endAdornment={desktop.machine === chosen ? <CheckIcon /> : undefined}
						key={desktop.machine}
						onClick={() => desktop.machine !== chosen && onChoose(desktop)}
						role="menuitemradio"
					>
						{desktop.isOffline ? `${desktop.name} (${t("offline")})` : desktop.name}
					</Menu.Item>
				))}
			</Menu.Group>
			<Menu.Separator />
		</>
	);
}

/**
 * Moves the session to another computer, as the picker below the chat does, for whoever may (`move`): into the folder it last had
 * there (`folders`), else into the home folder. Refused, it stays where it is, and `error` says why.
 */
function useMove(session: SessionId, folders: readonly FolderOn[], onMoved: () => void) {
	const { t } = useMessages(messages);
	const at = useConversationLocation(session, undefined);
	const agent = useSessionAgent(session, NOTHING);
	const configure = agent.kind === "ready" ? agent.held.can.configure : undefined;
	const action = useAction(configure);
	const [to, setTo] = useState<Desktop>();
	const [refused, setRefused] = useState<string>();
	const known = folders.find(({ machine }) => machine === to?.machine)?.folder;
	const asked = to === undefined || known !== undefined ? undefined : { workspace: session, machine: to.machine };
	const files = useHeld(Files, asked, HOME);
	const home = files.kind === "ready" ? files.held.data.home : undefined;
	const go = useEffectEvent(async () => {
		if (to === undefined || at.kind !== "ready" || configure === undefined) return;
		const folder = known ?? (home?.kind === "found" ? home.home : undefined);
		if (folder !== undefined) {
			const location = { machine: to.machine, folder };
			const moved = await action.run((ctx) => configure.moveLocation({ conversation: at.key, location }, ctx));
			if (moved.kind === "done") onMoved();
		} else if (home?.kind === "failed") setRefused(home.details);
		else setRefused(files.kind === "failed" ? files.error : t("unreachable", to.name));
		setTo(undefined);
	});
	const isKnown =
		to !== undefined && at.kind === "ready" && (known !== undefined || home !== undefined || WRONG.has(files.kind));
	useEffect(() => {
		if (isKnown) void go();
	}, [isKnown]);
	// Where nobody tells the folder (Pi's files plugin is off, or the computer went to sleep just now), he isn't on his way for ever.
	const late = useEffectEvent(() => {
		setRefused(t("unreachable", to!.name));
		setTo(undefined);
	});
	const isAsking = to !== undefined && !isKnown;
	useEffect(() => {
		if (!isAsking) return;
		const timer = setTimeout(() => late(), LATE_MS);
		return () => clearTimeout(timer);
	}, [isAsking]);
	return {
		to,
		machine: at.kind === "ready" ? at.chosen?.machine : undefined,
		error: action.error ?? refused,
		move:
			configure === undefined
				? undefined
				: (desktop: Desktop) => {
						setRefused(undefined);
						setTo(desktop);
					},
	};
}

/** So long it may take to hear where the home folder of a computer is. */
const LATE_MS = 15_000;

const WRONG: ReadonlySet<string> = new Set(["failed", "unavailable"]);
