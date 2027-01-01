// Asking him on his own page, where the chat is not in view: Pi's own field at the page's foot, writing where the chat's does and with the
// same draft, so that nobody has to go back and forth. What other plugins put into the field (voice) stands in it, too.

import { type SessionId, uuidv7 } from "@earendil-works/pi-roam/v1";
import type { AgentConversation } from "@earendil-works/pi-roam/v1/sessions";
import { type Held, useMessages } from "@earendil-works/pi-roam/v1/web";
import { Composer, type ComposerProps, TranscriptDock } from "@earendil-works/pi-roam/v1/web/transcript";
import { useMemo } from "react";
import { messages } from "./messages.ts";
import styles from "./pixi.module.css";

type Feed = Held<typeof AgentConversation>;

export function Ask(props: {
	readonly session: SessionId;
	readonly conversation: NonNullable<ComposerProps["where"]["conversation"]>;
	readonly feed: Feed;
	readonly isWorking: boolean;
	/** Something was sent. */
	readonly onSent: () => void;
}) {
	const { t } = useMessages(messages);
	const { session, conversation, feed, isWorking, onSent } = props;
	const { send, stop } = feed.can;
	const where = useMemo(() => ({ workspace: session, session, conversation }), [session, conversation]);
	if (send === undefined) return null;
	return (
		<div className={styles.dock} data-pixi-chat="">
			<TranscriptDock>
				<Composer
					draft={`${session}/${conversation}`}
					placeholder={t("askFor")}
					send={(parts, { whenBusy, to }, ctx) => {
						onSent();
						return send.submit({ parts: [...parts], whenBusy, to, requestId: uuidv7() }, ctx);
					}}
					slots={SLOTS}
					stop={isWorking ? stop?.abort : undefined}
					where={where}
				/>
			</TranscriptDock>
		</div>
	);
}

const SLOTS = ["controls", "suggestions", "attach"] as const;
