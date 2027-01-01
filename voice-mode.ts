// What the agent is told while somebody talks with it: the Voice mode plugin's own instructions (its prompt section `voice`: speech is
// transcribed, answers are heard, say what you are about to do before you use tools, hand on what takes long), turned on through that
// plugin's own switch on the session's worker, so that there is one text for the page and for him. A section that comes or goes is
// added to the conversation, so what the model has read of it stays cached.
//
// The switch (`VoiceMode` in its `contract.ts`) is restated here, as the door is (`voice-door.ts`). It is kept in the worker's memory and
// holds while it is held: it is set again when the worker began anew.

import {
	bool,
	type Ctx,
	method,
	nul,
	obj,
	opt,
	plugin,
	reportWarning,
	Session,
	SessionId,
	sleep,
	str,
	until,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { ConversationKey } from "@earendil-works/pi-roam/v1/harness";

const Language = str({ min: 2, max: 20, pattern: "^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8}){0,3}$" });

const VoiceMode = plugin("badlogic.voice").remote("mode", {
	version: 1,
	params: { session: SessionId, conversation: ConversationKey },
	hostAddress: ({ session }) => Session({ session }),
	admission: obj({}),
	state: { on: bool() },
	methods: { set: method(obj({ on: bool(), language: opt(Language) }), nul()) },
	ticks: {
		read: { gives: ["on"] },
		send: { gives: ["on", "set"] },
	},
});

/** How long the switch may take before a talk begins without it, and how long until it is tried again. */
const SETS_MS = 3_000;
const AGAIN_MS = 2_000;

/** Turns the instructions on for `conversation`; resolves once they are, or it took too long. They go when `during` ends. */
export async function speakAs(session: SessionId, conversation: string, during: AbortSignal, ctx: Ctx): Promise<void> {
	const isOn = Promise.withResolvers<void>();
	const ends = new Promise<"ends">((resolve) => {
		if (during.aborted) resolve("ends");
		during.addEventListener("abort", () => resolve("ends"), { once: true });
	});
	const keep = async () => {
		for (let isTold = false; !during.aborted; ) {
			try {
				const held = await ctx.get(VoiceMode, { session, conversation: conversation as ConversationKey });
				const mode = withTicks(held, "send");
				if (mode === undefined) throw new Error("it is not given to the server");
				await mode.set({ on: true }, ctx);
				isOn.resolve();
				const how = await Promise.race([
					ends,
					until(mode.on, (on) => on, ctx).then(() => until(mode.on, (on) => !on, ctx)),
				]);
				if (how === "ends") await mode.set({ on: false }, ctx);
			} catch (error) {
				if (ctx.abortSignal?.aborted === true) return;
				if (!isTold) reportWarning(`pixi: the agent does not know that it is talked with: ${String(error)}`, ctx);
				isTold = true;
				await Promise.race([ends, sleep(AGAIN_MS, ctx).catch(() => {})]);
			}
		}
	};
	void keep();
	await Promise.race([isOn.promise, ends, sleep(SETS_MS, ctx).catch(() => {})]);
}
