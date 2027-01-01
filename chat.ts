// What the page knows of the session's main conversation: whether it works, and what it said last. He shows it as on the desktop.

import type { SessionId } from "@earendil-works/pi-roam/v1";
import { AgentConversation } from "@earendil-works/pi-roam/v1/sessions";
import { type ConversationView, type EntryRecord, useHeld, useWatch } from "@earendil-works/pi-roam/v1/web";
import { useFailureWords, useSessionAgent } from "@earendil-works/pi-roam/v1/web/sessions";
import { useMemo, useState } from "react";
import { bubbleText } from "./words.ts";
import { type Work, workOf } from "./work.ts";

const RUNS = ["main", "conversations"] as const;
const NOTHING = [] as const;

/** The main conversation of `session`: `work`, while it works; `said`, its last answer since this page shows it, or why none came. */
export function useChat(session: SessionId) {
	const agent = useSessionAgent(session, RUNS);
	const data = agent.kind === "ready" ? agent.held.data : undefined;
	const main = data?.main ?? undefined;
	const run = data?.conversations.rows.find(({ conversation }) => conversation === main)?.run;
	const hold = useHeld(AgentConversation, main === undefined ? undefined : { session, conversation: main }, NOTHING);
	const feed = hold.kind === "ready" ? hold.held : undefined;
	// The feed sends Durable's own shape.
	const view = useWatch(feed?.can.read?.view) as ConversationView | null | undefined;
	const [since] = useState(() => Date.now());
	const answer = useMemo(() => lastAnswer(view?.entries ?? [], since), [view, since]);
	const work: Work | undefined = workOf(run);
	const failure = useFailureWords(run?.kind === "failed" && Number(data ? lastOf(data, main) : 0) >= since ? run : undefined);
	return { main, feed, work, said: work === undefined ? (failure ?? answer) : undefined };
}

const lastOf = (
	data: { readonly conversations: { readonly rows: readonly { conversation: unknown; lastActivityAt: unknown }[] } },
	main: unknown,
) => data.conversations.rows.find(({ conversation }) => conversation === main)?.lastActivityAt ?? 0;

/** The words that ended the newest run, unless they are older than `since` or somebody wrote after them. */
function lastAnswer(entries: readonly EntryRecord[], since: number): string | undefined {
	for (const { kind, model } of entries.toReversed()) {
		const message = model?.[0];
		if (kind === "pi.user") return undefined;
		if (message?.role !== "assistant" || message.stopReason !== "stop") continue;
		if (Number(new Date(message.timestamp)) < since) return undefined;
		const text = message.content.flatMap((part) => (part.type === "text" ? [part.text] : [])).join("");
		return bubbleText(text) || undefined;
	}
	return undefined;
}
