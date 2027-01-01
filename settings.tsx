// His settings: what a person must be able to switch without asking him. How he looks and talks, and where he is, is no setting: that
// is his page's.

import { Input } from "@earendil-works/elanor-react";
import {
	ErrorLine,
	PickRow,
	RowList,
	SwitchRow,
	type ThingSettingsProps,
	useAction,
	useMessages,
	ValueRow,
} from "@earendil-works/pi-roam/v1/web";
import { useEffect, useEffectEvent, useId, useState } from "react";
import type { CreatureKind, Talk, VoiceState } from "./contract.ts";
import { messages } from "./messages.ts";
import styles from "./pixi.module.css";

/** What they read. */
export const SETTINGS_READS = ["size", "talk", "speaks", "looks", "unread", "key"] as const;
type Props = ThingSettingsProps<typeof CreatureKind, typeof SETTINGS_READS>;
type Held = Props["held"];

const SIZES = [
	{ value: "small", size: 0.7 },
	{ value: "middle", size: 1 },
	{ value: "large", size: 1.5 },
	{ value: "huge", size: 2 },
] as const;
type Size = (typeof SIZES)[number]["value"];

export function PixiSettings({ held, readOnly }: Props) {
	const { t } = useMessages(messages);
	const action = useAction(held);
	const voice = useVoice(held);
	const { size, talk, speaks, looks, unread, key } = held.data;
	const edit = readOnly ? undefined : held.can.edit;
	return (
		<>
			<RowList>
				<PickRow<Size | "">
					data={{ "data-pixi-size": "" }}
					label={t("size")}
					onPick={
						edit &&
						((next) => {
							const chosen = SIZES.find(({ value }) => value === next);
							if (chosen) void action.overlap((ctx) => edit.setUp({ size: chosen.size }, ctx));
						})
					}
					options={SIZES.map(({ value }) => ({ value, label: t(value) }))}
					// He may have been told one in between.
					placeholder={`${Math.round(size * 100)} %`}
					value={SIZES.find((one) => one.size === size)?.value ?? ""}
				/>
				<PickRow<Talk>
					data={{ "data-pixi-talk": "" }}
					label={t("talk")}
					onPick={edit && ((next) => void action.overlap((ctx) => edit.setUp({ talk: next }, ctx)))}
					options={(["quiet", "normal", "chatty"] as const).map((value) => ({ value, label: t(value) }))}
					value={talk}
				/>
				<SwitchRow
					checked={speaks && voice === "ready"}
					data={{ "data-pixi-aloud": voice ?? "" }}
					description={voice === undefined ? undefined : t(voice)}
					disabled={voice !== "ready"}
					label={t("aloud")}
					onChange={edit && ((next) => void action.overlap((ctx) => edit.setSpeaks({ speaks: next }, ctx)))}
				/>
				<SwitchRow
					checked={looks}
					data={{ "data-pixi-looks": "" }}
					description={t("looksNote")}
					label={t("looksAt")}
					onChange={edit && ((next) => void action.overlap((ctx) => edit.setLooks({ looks: next }, ctx)))}
				/>
				<ValueRow
					control={
						<Input
							aria-label={t("key")}
							className={styles.key}
							data-pixi-key=""
							disabled={edit === undefined}
							maxLength={1}
							onFocus={(event) => event.currentTarget.select()}
							onValueChange={(next) => {
								const letter = next.toUpperCase();
								if (/^[A-Z]$/.test(letter)) void action.overlap((ctx) => edit!.setKey({ key: letter }, ctx));
							}}
							value={key}
						/>
					}
					description={t("keyNote")}
					label={t("key")}
				/>
			</RowList>
			<Names
				disabled={edit === undefined}
				names={unread}
				onSave={(names) => void action.overlap((ctx) => edit!.setLooks({ unread: names }, ctx))}
			/>
			<ErrorLine text={action.error} />
		</>
	);
}

/** How often it is looked whether speech is there by now. */
const AGAIN_MS = 10_000;

/** Whether he can speak, asked again until he can. */
function useVoice(held: Held): VoiceState | undefined {
	const { read } = held.can;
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
	return state;
}

/** The programs he never reads, in a line, saved when one leaves it. */
function Names(props: {
	readonly names: readonly string[];
	readonly disabled: boolean;
	readonly onSave: (names: string[]) => void;
}) {
	const { t } = useMessages(messages);
	const id = useId();
	const { names, disabled, onSave } = props;
	const [text, setText] = useState<string>();
	const save = () => {
		if (text === undefined) return;
		setText(undefined);
		const all = text.split(",").map((name) => name.trim().slice(0, 80));
		onSave([...new Set(all)].filter((name) => name !== "").slice(0, 100));
	};
	return (
		<div className={styles.names}>
			<label htmlFor={id}>{t("unread")}</label>
			<Input
				aria-describedby={`${id}-note`}
				data-pixi-unread=""
				disabled={disabled}
				id={id}
				onBlur={save}
				onKeyDown={(event) => event.key === "Enter" && save()}
				onValueChange={setText}
				value={text ?? names.join(", ")}
			/>
			<span className={styles.note} id={`${id}-note`}>
				{t("unreadNote")}
			</span>
		</div>
	);
}
