// The looks there are, small: the ready ones, then the saved ones; below them what he has on by its name, to save or to delete.

import { Button, Input } from "@earendil-works/elanor-react";
import { ConfirmPopover, ErrorLine, useAction, useMessages } from "@earendil-works/pi-roam/v1/web";
import { useMemo, useState } from "react";
import { finished, type LookData, READY, type Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import styles from "./pixi.module.css";
import type { Held } from "./pixi-view.tsx";
import { Portrait } from "./stage.tsx";

/** What he is called in this look: the name it was given, or the ready one's. */
export const nameOf = ({ look, changes }: Wears): string => String(changes.name ?? READY.get(look)?.name ?? look);

/** A look one can put on him: `name` as people read it, `look` as `change` takes it; `text` tells two apart. */
type Offered = { readonly name: string; readonly key: string; readonly look: LookData; readonly text: string };

const offered = (key: string, name: string, wears: Wears): Offered[] => {
	const look = finished(wears);
	return look === undefined ? [] : [{ key, name, look, text: JSON.stringify(look) }];
};

const READY_LOOKS = [...READY].flatMap(([key, { name }]) => offered(key, String(name), { look: key, changes: {} }));

/** How many saved looks are seen at once. */
const SAVED_SHOWN = 9;

export function Shelf({ held }: { readonly held: Held }) {
	const { t } = useMessages(messages);
	const { wears, saved } = held.data;
	const edit = held.can.edit!;
	const action = useAction(held);
	const own = useMemo(() => saved.flatMap(({ name, wears }) => offered(name, name, wears)), [saved]);
	const worn = useMemo(() => JSON.stringify(finished(wears)), [wears]);
	const isOwn = own.find(({ text }) => text === worn);
	const isOn = isOwn ?? READY_LOOKS.find(({ text }) => text === worn);
	// So many that the page would be theirs: the rest is a step away.
	const [isWhole, setWhole] = useState(false);
	const shown = isWhole || own.length <= SAVED_SHOWN ? own : own.slice(0, SAVED_SHOWN);
	const all = isOwn === undefined || shown.includes(isOwn) ? shown : [...shown, isOwn];
	return (
		<div className={styles.shelf}>
			{/* biome-ignore lint/a11y/useSemanticElements: a fieldset draws a frame of its own */}
			<div aria-label={t("looks")} className={styles.tiles} role="group">
				{[...READY_LOOKS, ...all].map((one) => (
					<button
						aria-label={one.name}
						aria-pressed={one === isOn}
						className={styles.tile}
						data-pixi-look={one.name}
						key={`${own.includes(one) ? "saved" : "ready"} ${one.key}`}
						onClick={() => void action.overlap((ctx) => edit.change({ look: one.key }, ctx))}
						title={one.name}
						type="button"
					>
						<Portrait look={one.look} />
					</button>
				))}
			</div>
			{all.length < own.length && (
				<Button className={styles.more} data-pixi-more="" hierarchy="tertiary" onClick={() => setWhole(true)}>
					{t("allSaved", own.length)}
				</Button>
			)}
			<Worn
				forget={isOwn && ((ctx) => edit.forget({ name: isOwn.name }, ctx))}
				key={worn}
				name={nameOf(wears)}
				save={
					isOn === undefined
						? async (name) => (await action.run((ctx) => edit.save({ name }, ctx))).kind === "done"
						: undefined
				}
			/>
			<ErrorLine text={action.error} />
		</div>
	);
}

type Forget = Parameters<typeof ConfirmPopover>[0]["onConfirm"];

/** What he has on: a saved look can be deleted, one that is not there yet saved under a name. */
function Worn(props: {
	readonly name: string;
	readonly save: ((name: string) => Promise<boolean>) | undefined;
	readonly forget: ((...args: Parameters<Forget>) => Promise<unknown>) | undefined;
}) {
	const { t } = useMessages(messages);
	const { name, save, forget } = props;
	const [draft, setDraft] = useState<string>();
	if (save !== undefined && draft !== undefined)
		return (
			<form
				className={styles.line}
				onSubmit={(event) => {
					event.preventDefault();
					if (draft.trim() !== "") void save(draft.trim());
				}}
			>
				<Input
					aria-label={t("lookName")}
					autoFocus
					className={styles.grow}
					data-pixi-name=""
					maxLength={40}
					onKeyDown={(event) => event.key === "Escape" && setDraft(undefined)}
					onValueChange={setDraft}
					placeholder={t("lookName")}
					value={draft}
				/>
				<Button hierarchy="tertiary" onClick={() => setDraft(undefined)}>
					{t("cancel")}
				</Button>
				<Button data-pixi-save="" disabled={draft.trim() === ""} type="submit">
					{t("save")}
				</Button>
			</form>
		);
	return (
		<div className={styles.line}>
			<span className={styles.grow} data-pixi-worn="">
				{name}
			</span>
			{save !== undefined && (
				<Button data-pixi-keep="" hierarchy="tertiary" onClick={() => setDraft("")}>
					{t("keep")}
				</Button>
			)}
			{forget !== undefined && (
				<ConfirmPopover
					act={t("forgetYes")}
					data={{ "data-pixi-forget-ask": "" }}
					onConfirm={async (ctx) => void (await forget(ctx))}
					text={t("forgetNote")}
					title={t("forgetAsk", name)}
					trigger={
						<Button data-pixi-forget={name} hierarchy="tertiary">
							{t("forgetYes")}
						</Button>
					}
				/>
			)}
		</div>
	);
}
