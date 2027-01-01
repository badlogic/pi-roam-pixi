// Whether he can speak here, for his page and his settings: the Voice mode plugin is there, but speech may not be set up, or just now be.

import { type ThingViewProps, useAction } from "@earendil-works/pi-roam/v1/web";
import { useEffect, useEffectEvent, useState } from "react";
import type { CreatureKind, VoiceState } from "./contract.ts";

/** How often it is looked whether speech is there by now. */
const AGAIN_MS = 10_000;

/** What it takes of him: nothing he shows, only his answer. */
type Asked = ThingViewProps<typeof CreatureKind, readonly []>["held"];

/** Whether he can speak, asked again until he can. */
export function useVoice(held: Asked): VoiceState | undefined {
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
