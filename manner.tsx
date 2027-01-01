// How he talks: his personality, one plain text that his person and his agent both write. Changed in place and saved by hand, as it
// is read before every answer; what somebody else wrote meanwhile is never lost over it, nor is what one typed.

import { Button, TextArea } from "@earendil-works/elanor-react";
import { ErrorLine, useAction, useMessages } from "@earendil-works/pi-roam/v1/web";
import { useId, useState } from "react";
import { messages } from "./messages.ts";
import { PERSONALITY_MAX } from "./personality.ts";
import styles from "./pixi.module.css";
import type { Held } from "./pixi-view.tsx";

/** What one typed, and the text one began from. */
type Draft = { readonly text: string; readonly from: string };

export function Manner({ held }: { readonly held: Held }) {
	const { t } = useMessages(messages);
	const id = useId();
	const { edit } = held.can;
	const { text, isDefault, before } = held.data.personality;
	const action = useAction(held);
	const [draft, setDraft] = useState<Draft>();
	const isStale = draft !== undefined && draft.from !== text;
	/** Writes `next`; written from an older text than the one there is, it stays typed and says so. */
	const write = (next: { readonly text?: string; readonly from: string }) =>
		action.run(async (ctx) => {
			const now = await edit!.setPersonality(next, ctx);
			if (now.isChanged) setDraft(undefined);
		});
	const save = () => draft && void write({ text: draft.text, from: text });
	return (
		<section className={styles.manner}>
			<label className={styles.label} htmlFor={id}>
				{t("talks")}
			</label>
			<TextArea
				className={styles.text}
				data-pixi-personality=""
				id={id}
				maxLength={PERSONALITY_MAX}
				onKeyDown={(event) => {
					if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
					event.preventDefault();
					save();
				}}
				onValueChange={(next) => {
					const from = draft?.from ?? text;
					setDraft(next === from && from === text ? undefined : { text: next, from });
				}}
				placeholder={t("noManner")}
				readOnly={edit === undefined}
				value={draft?.text ?? text}
			/>
			{edit !== undefined && (
				<div className={styles.line}>
					<span aria-live="polite" className={styles.grow}>
						{isStale ? t("changedMeanwhile") : ""}
					</span>
					{draft !== undefined ? (
						<>
							<Button data-pixi-talk-cancel="" hierarchy="tertiary" onClick={() => setDraft(undefined)}>
								{isStale ? t("takeTheirs") : t("cancel")}
							</Button>
							<Button data-pixi-talk-save="" onClick={save} pending={action.pending}>
								{isStale ? t("keepMine") : t("save")}
							</Button>
						</>
					) : (
						<>
							{before > 0 && (
								<Button
									data-pixi-talk-back=""
									hierarchy="tertiary"
									onClick={() => void action.run((ctx) => edit.backPersonality({}, ctx))}
								>
									{t("undoTalk")}
								</Button>
							)}
							{!isDefault && (
								<Button
									data-pixi-talk-first=""
									hierarchy="tertiary"
									onClick={() => void write({ from: text })}
								>
									{t("asHeCame")}
								</Button>
							)}
						</>
					)}
				</div>
			)}
			<ErrorLine text={action.error} />
		</section>
	);
}
