// His view, beside the chat or on a phone: him alive, his moods to try, and what is quickest to choose with a finger: a look,
// another one's eyes, hands or extras, colours, a saved one, the one before. Everything else the agent does, in the chat.
// It needs no desktop: what is chosen here he wears when he gets there, and at once where he is.

import { Button, IconButton, Input, SegmentedControl, Stack, Text } from "@earendil-works/elanor-react";
import {
	CloseIcon,
	ErrorLine,
	RowList,
	SwitchRow,
	type ThingViewProps,
	useAction,
	useMessages,
} from "@earendil-works/pi-roam/v1/web";
import { useEffect, useEffectEvent, useMemo, useState } from "react";
import type { CreatureKind, VoiceState } from "./contract.ts";
import type { Pose } from "./drawing.ts";
import { finished, type LookChange, type LookData, READY, SWAPS, type Swap, type Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import styles from "./pixi.module.css";
import { Portrait, Stage } from "./stage.tsx";

/** What the view reads of him. */
export const READS = ["out", "where", "wears", "saved", "before", "speaks", "looks"] as const;
type Held = ThingViewProps<typeof CreatureKind, typeof READS>["held"];

/** The poses to try. */
const TRIES = ["calm", "happy", "love", "sad", "angry", "surprised", "sleepy", "think", "sleep", "held"] as const;

/** Colours that go together, for his red, blue and yellow block; lids and cheeks follow the red one. */
const PALETTES = [
	{ red: "#ee9088", blue: "#4f98c1", yellow: "#eebd5c", lid: "#e27d74", cheek: "#d9635f" },
	{ red: "#f2b8c6", blue: "#a9c9e8", yellow: "#f6e3a1", lid: "#e6a3b4", cheek: "#e0809a" },
	{ red: "#7fae7a", blue: "#4d7f78", yellow: "#d8c56a", lid: "#6f9d6b", cheek: "#5c8a58" },
	{ red: "#8f7cc9", blue: "#454f9b", yellow: "#e59ac0", lid: "#7e6bb8", cheek: "#6b58a6" },
	{ red: "#e8804a", blue: "#7a4a35", yellow: "#f3cf7a", lid: "#d56f3b", cheek: "#c25a2c" },
	{ red: "#8d9299", blue: "#4b5058", yellow: "#c9cdd2", lid: "#7c8188", cheek: "#6b7077" },
] as const;

const BLOCKS = ["red", "blue", "yellow"] as const;

type Tab = "looks" | Swap | "colours";
const TABS: readonly Tab[] = ["looks", ...SWAPS, "colours"];

/** Him, and what there is to choose. */
export function PixiView({ held }: ThingViewProps<typeof CreatureKind, typeof READS>) {
	const { t } = useMessages(messages);
	const { out, where, wears, saved, before } = held.data;
	const [pose, setPose] = useState<Pose>("calm");
	const [tab, setTab] = useState<Tab>("looks");
	const action = useAction(held);
	const { edit } = held.can;
	const look = useMemo(() => finished(wears), [wears]);
	const change = (what: LookChange) => action.run((ctx) => edit!.change(what, ctx));
	// Lost from sight, he goes in and comes out anew: he falls in at the top of the main screen.
	const [isBringing, setBringing] = useState(false);
	const letOut = useEffectEvent(() => void action.overlap((ctx) => edit?.setOut({ out: true }, ctx) ?? null));
	const isIn = !out && where.kind === "away";
	useEffect(() => {
		if (!isBringing || !isIn) return;
		setBringing(false);
		letOut();
	}, [isBringing, isIn]);
	const line = !out
		? t("away")
		: where.kind === "here"
			? t("here", where.machine)
			: where.kind === "stuck"
				? t("stuck", where.why)
				: t("coming", where.machine);
	return (
		<Stack className={styles.view} data-pixi-view="" gap="medium">
			<Stack className={styles.top} gap="medium">
				{look !== undefined && <Stage label={t("looksLike", nameOf(wears))} look={look} pose={pose} />}
				{/* Which computer he is on is the first thing to know where one doesn't see him. */}
				<Text className={styles.where} data-pixi-where={out ? where.kind : "away"}>
					{line}
				</Text>
				<Stack align="center" direction="row" gap="xSmall" wrap="wrap" className={styles.middle}>
					{TRIES.map((mood) => (
						<Button
							aria-pressed={mood === pose}
							data-pixi-try={mood}
							density="compact"
							hierarchy={mood === pose ? "secondary" : "tertiary"}
							key={mood}
							onClick={() => setPose(mood)}
						>
							{t(mood)}
						</Button>
					))}
				</Stack>
				{edit !== undefined && (
					<SegmentedControl.Root
						aria-label={t("choose")}
						className={styles.tabs}
						onValueChange={([next]) => next !== undefined && setTab(next as Tab)}
						value={[tab]}
					>
						{TABS.map((one) => (
							<SegmentedControl.Item data-pixi-tab={one} key={one} value={one}>
								{t(one)}
							</SegmentedControl.Item>
						))}
					</SegmentedControl.Root>
				)}
			</Stack>
			<Aloud held={held} />
			{edit !== undefined && (
				<>
					<Text>{t("askHim")}</Text>
					{tab === "looks" ? (
						<Looks
							busy={action.pending}
							change={change}
							forget={(name) => action.run((ctx) => edit.forget({ name }, ctx))}
							saved={saved}
							wears={wears}
						/>
					) : tab === "colours" ? (
						<Colours change={change} look={look ?? {}} />
					) : (
						<Swaps busy={action.pending} change={change} swap={tab} wears={wears} />
					)}
					<ErrorLine text={action.error} />
					<Keep
						back={before > 0 ? () => action.run((ctx) => edit.back({}, ctx)) : undefined}
						save={(name) => action.run((ctx) => edit.save({ name }, ctx))}
					/>
				</>
			)}
			<Stack align="center" direction="row" gap="auto" wrap="wrap">
				{edit !== undefined && (
					<Stack align="center" direction="row" gap="small" wrap="wrap">
						{out && (
							<Button
								data-pixi-bring=""
								hierarchy="tertiary"
								onClick={() => {
									setBringing(true);
									void action.run((ctx) => edit.setOut({ out: false }, ctx));
								}}
								pending={isBringing}
							>
								{t("bringBack")}
							</Button>
						)}
						<Button
							data-pixi-out={!out}
							hierarchy={out ? "tertiary" : "primary"}
							onClick={() => action.run((ctx) => edit.setOut({ out: !out }, ctx))}
							pending={action.pending}
						>
							{out ? t("takeIn") : t("letOut")}
						</Button>
					</Stack>
				)}
			</Stack>
		</Stack>
	);
}

/** How often it is looked whether speech is there by now. */
const AGAIN_MS = 10_000;

/** Whether he says aloud what stands in his bubble; where he can't, what is missing. */
function Aloud({ held }: { readonly held: Held }) {
	const { t } = useMessages(messages);
	const { read, edit } = held.can;
	const { speaks, looks } = held.data;
	const action = useAction(held);
	const [state, setState] = useState<VoiceState>();
	const ask = useEffectEvent(async () => {
		const answer = await action.overlap((ctx) => read?.voiceState({}, ctx));
		if (answer.kind === "done" && answer.value !== undefined) setState(answer.value.state);
	});
	useEffect(() => {
		void ask();
		if (state === "ready") return;
		const timer = setInterval(() => void ask(), AGAIN_MS);
		return () => clearInterval(timer);
	}, [state]);
	if (state === undefined) return null;
	return (
		<div className={styles.aloud}>
			<RowList>
				<SwitchRow
					checked={speaks && state === "ready"}
					data={{ "data-pixi-aloud": state }}
					description={state === "ready" ? t("aloudNote") : t(state)}
					disabled={edit === undefined || state !== "ready"}
					label={t("aloud")}
					onChange={(next) => action.run((ctx) => edit!.setSpeaks({ speaks: next }, ctx))}
				/>
				<SwitchRow
					checked={looks}
					data={{ "data-pixi-looks": "" }}
					description={t("looksNote")}
					disabled={edit === undefined}
					label={t("looksAt")}
					onChange={(next) => action.run((ctx) => edit!.setLooks({ looks: next }, ctx))}
				/>
			</RowList>
		</div>
	);
}

/** What he is called in this look: the name it was given, or the ready one's. */
const nameOf = ({ look, changes }: Wears): string => String(changes.name ?? READY.get(look)?.name ?? look);

type Choosing = { readonly wears: Wears; readonly change: (what: LookChange) => void; readonly busy: boolean };

/** Every look there is, the saved ones first; those can be deleted. */
function Looks({
	wears,
	change,
	saved,
	busy,
	forget,
}: Choosing & { readonly saved: Held["data"]["saved"]; readonly forget: (name: string) => void }) {
	const { t } = useMessages(messages);
	const [asked, setAsked] = useState<string>();
	const wornNow = JSON.stringify(finished(wears));
	const own = useMemo(() => saved.map(({ name, wears }) => ({ name, look: finished(wears) })), [saved]);
	return (
		<div className={styles.choices}>
			{own.map(({ name, look }) => (
				<div className={styles.own} key={`saved ${name}`}>
					{look !== undefined && (
						<Choice
							busy={busy}
							isOn={JSON.stringify(look) === wornNow}
							look={look}
							name={name}
							onChoose={() => change({ look: name })}
						/>
					)}
					{asked === name ? (
						<div className={styles.asked}>
							<Text>{t("forgetAsk", name)}</Text>
							<Button
								data-pixi-forget-yes=""
								density="compact"
								onClick={() => {
									setAsked(undefined);
									forget(name);
								}}
								semantic="negative"
							>
								{t("forgetYes")}
							</Button>
							<Button density="compact" hierarchy="tertiary" onClick={() => setAsked(undefined)}>
								{t("forgetNo")}
							</Button>
						</div>
					) : (
						<IconButton
							aria-label={t("forget", name)}
							className={styles.forget}
							data-pixi-forget={name}
							onClick={() => setAsked(name)}
						>
							<CloseIcon />
						</IconButton>
					)}
				</div>
			))}
			{READY_LOOKS.map(({ key, look }) => (
				<Choice
					busy={busy}
					isOn={JSON.stringify(look) === wornNow}
					key={key}
					look={look}
					name={String(look.name)}
					onChoose={() => change({ look: key })}
				/>
			))}
		</div>
	);
}

const READY_LOOKS = [...READY.keys()].map((key) => ({ key, look: finished({ look: key, changes: {} })! }));

/** Him with every other look's eyes, hands or extras. */
function Swaps({ wears, change, swap, busy }: Choosing & { readonly swap: Swap }) {
	const all = useMemo(
		() => [...READY].map(([key, { name }]) => ({ key, name, look: finished({ ...wears, [swap]: key }) })),
		[wears, swap],
	);
	return (
		<div className={styles.choices}>
			{all.map(
				({ key, name, look }) =>
					look !== undefined && (
						<Choice
							busy={busy}
							isOn={(wears[swap] ?? wears.look) === key}
							key={key}
							look={look}
							name={String(name)}
							onChoose={() => change({ [swap]: key })}
						/>
					),
			)}
		</div>
	);
}

function Choice({
	look,
	name,
	isOn,
	busy,
	onChoose,
}: {
	readonly look: LookData;
	readonly name: string;
	readonly isOn: boolean;
	readonly busy: boolean;
	readonly onChoose: () => void;
}) {
	return (
		<button
			aria-pressed={isOn}
			className={styles.choice}
			data-pixi-look={name}
			disabled={busy}
			onClick={onChoose}
			type="button"
		>
			<Portrait look={look} />
			<span className={styles.name}>{name}</span>
		</button>
	);
}

/** How long a colour is held before it is his: a picker tells of every one on the way. */
const SETTLES_MS = 250;

function Colours({ look, change }: { readonly look: LookData; readonly change: (what: LookChange) => void }) {
	const { t } = useMessages(messages);
	const now = look.colours as Readonly<Record<string, string>>;
	const [picked, setPicked] = useState<{ readonly block: string; readonly colour: string }>();
	const settle = useEffectEvent(({ block, colour }: NonNullable<typeof picked>) => {
		change({ change: { colours: { [block]: colour } } });
		setPicked(undefined);
	});
	useEffect(() => {
		if (picked === undefined) return;
		const timer = setTimeout(() => settle(picked), SETTLES_MS);
		return () => clearTimeout(timer);
	}, [picked]);
	return (
		<Stack gap="medium">
			<div className={styles.choices}>
				{PALETTES.map((colours, i) => (
					<button
						aria-label={t("palette", i + 1)}
						aria-pressed={BLOCKS.every((block) => now[block] === colours[block])}
						className={styles.choice}
						data-pixi-palette={i}
						key={colours.red}
						onClick={() => change({ change: { colours: { ...colours } } })}
						type="button"
					>
						<span className={styles.dots}>
							{BLOCKS.map((block) => (
								<span className={styles.dot} key={block} style={{ background: colours[block] }} />
							))}
						</span>
					</button>
				))}
			</div>
			<Stack align="center" direction="row" gap="small" wrap="wrap">
				{BLOCKS.map((block) => (
					<input
						aria-label={t(block)}
						className={styles.colour}
						key={block}
						onChange={(event) => setPicked({ block, colour: event.target.value })}
						type="color"
						value={picked?.block === block ? picked.colour : now[block]}
					/>
				))}
				<Text>{t("ownColours")}</Text>
			</Stack>
		</Stack>
	);
}

/** Keeping what he has on under a name, and the look before. */
function Keep({
	back,
	save,
}: {
	readonly back: (() => void) | undefined;
	readonly save: (name: string) => Promise<{ readonly kind: string }>;
}) {
	const { t } = useMessages(messages);
	const [name, setName] = useState("");
	const keep = async () => {
		if (name.trim() !== "" && (await save(name.trim())).kind === "done") setName("");
	};
	return (
		<form
			onSubmit={(event) => {
				event.preventDefault();
				void keep();
			}}
		>
			<Stack align="center" direction="row" gap="small" wrap="wrap">
				<Input
					aria-label={t("lookName")}
					className={styles.save}
					data-pixi-name=""
					maxLength={40}
					onChange={(event) => setName(event.target.value)}
					placeholder={t("lookName")}
					value={name}
				/>
				<Button data-pixi-save="" disabled={name.trim() === ""} type="submit">
					{t("save")}
				</Button>
				<Button data-pixi-back="" disabled={back === undefined} hierarchy="tertiary" onClick={back}>
					{t("back")}
				</Button>
			</Stack>
		</form>
	);
}
