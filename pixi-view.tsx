// His view, beside the chat or on a phone: him alive, where he is, the looks there are, and how he talks. Everything else one asks him
// for: in the chat, or, where that is not in view, right here. It needs no desktop: what is chosen here he wears when he gets there, and
// at once where he is.

import { IconButton } from "@earendil-works/elanor-react";
import { sessionOf } from "@earendil-works/pi-roam/v1";
import {
	CloseIcon,
	type ThingViewProps,
	UndoIcon,
	useAction,
	useMessages,
	useNarrowViewport,
} from "@earendil-works/pi-roam/v1/web";
import { type CSSProperties, useMemo, useRef, useState } from "react";
import { Ask } from "./ask.tsx";
import { useChat } from "./chat.ts";
import type { CreatureKind } from "./contract.ts";
import { finished } from "./looks.ts";
import { Manner } from "./manner.tsx";
import { messages } from "./messages.ts";
import styles from "./pixi.module.css";
import { Place } from "./place.tsx";
import { nameOf, Shelf } from "./shelf.tsx";
import { SpeechNote } from "./speech-note.tsx";
import { Stage } from "./stage.tsx";
import { useVoice } from "./use-voice.ts";

/** What the view reads of him. */
export const READS = ["out", "where", "wears", "saved", "before", "personality", "folders"] as const;
export type Held = ThingViewProps<typeof CreatureKind, typeof READS>["held"];

const DOES = { think: "doesThink", read: "doesRead", write: "doesWrite", run: "doesRun", wait: "doesWait" } as const;

export function PixiView({ held, workspace }: ThingViewProps<typeof CreatureKind, typeof READS>) {
	const { t } = useMessages(messages);
	// On a phone he covers the chat; elsewhere it stands beside him.
	const isNarrow = useNarrowViewport();
	const session = sessionOf(workspace);
	const { main, feed, work, said } = useChat(session);
	const [read, setRead] = useState<string>();
	const words = work !== undefined ? t(DOES[work]) : said === read ? undefined : said;
	const top = useRef<HTMLDivElement>(null);
	const { wears, before } = held.data;
	const { edit } = held.can;
	const action = useAction(held);
	const look = useMemo(() => finished(wears), [wears]);
	const voice = useVoice(held);
	// The wall and the floor behind him are in a breath of his own colours.
	const { red, yellow } = (look?.colours ?? {}) as Readonly<Record<string, string>>;
	return (
		<div className={styles.page} style={{ "--pixi-red": red, "--pixi-yellow": yellow } as CSSProperties}>
			<div className={styles.view} data-narrow={isNarrow || undefined} data-pixi-view="" ref={top}>
				<div className={styles.him}>
					<div className={styles.scene}>
						{/* biome-ignore lint/a11y/useSemanticElements: no result of a form */}
						<div aria-label={t("saidLast")} className={styles.said} role="status">
							{words !== undefined && (
								<div className={styles.bubble} data-pixi-said={work ?? ""} data-quiet={work && ""}>
									<div className={styles.words}>{words}</div>
									{work === undefined && (
										<IconButton
											aria-label={t("close")}
											className={styles.close}
											onClick={() => setRead(said)}
										>
											<CloseIcon />
										</IconButton>
									)}
								</div>
							)}
						</div>
						{look !== undefined && (
							<Stage
								does={work === undefined ? "calm" : "think"}
								label={`${t("looksLike", nameOf(wears))}. ${t("tries")}`}
								look={look}
								say={(mood) => t(mood)}
							/>
						)}
						{edit !== undefined && before > 0 && (
							<IconButton
								aria-label={t("undoLook")}
								className={styles.undo}
								data-pixi-back=""
								onClick={() => void action.run((ctx) => edit.back({}, ctx))}
								title={t("undoLook")}
							>
								<UndoIcon />
							</IconButton>
						)}
					</div>
					<Place held={held} session={session} />
					{voice !== undefined && voice !== "ready" && <SpeechNote state={voice} workspace={workspace} />}
				</div>
				<div className={styles.rest}>
					{edit !== undefined && <Shelf held={held} />}
					{edit !== undefined && !isNarrow && <p className={styles.hint}>{t("askInChat")}</p>}
					<Manner held={held} />
				</div>
			</div>
			{isNarrow && main !== undefined && feed !== undefined && (
				<Ask
					conversation={main}
					feed={feed}
					isWorking={work !== undefined}
					onSent={() => top.current?.scrollIntoView({ block: "start" })}
					session={session}
				/>
			)}
		</div>
	);
}
