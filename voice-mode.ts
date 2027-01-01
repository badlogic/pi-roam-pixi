// What the agent is told while somebody talks with it: the Voice mode plugin's own instructions (its prompt section `voice`: speech is
// transcribed, answers are heard, say what you are about to do before you use tools, hand on what takes long), so that there is one text
// for the page and for him. A section that comes or goes is added to the conversation, so what the model has read of it stays cached.
//
// From 0.4.2 on that plugin's door holds it for him (`speaking`). Before, he sets its switch on the session's worker himself: `VoiceMode`
// in its `contract.ts`, restated here as the door is (`voice-door.ts`). That one is kept in the worker's memory and is set again when the
// worker began anew. It can go once nobody has 0.4.1 any more.

import {
	bool,
	type Ctx,
	method,
	nul,
	obj,
	opt,
	type PersonId,
	type PiRoamPrincipal,
	plugin,
	reportWarning,
	Session,
	SessionId,
	sleep,
	str,
	until,
	untilAborted,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { ConversationKey } from "@earendil-works/pi-roam/v1/harness";
import type { SpeechDoor } from "./voice-door.ts";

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

/** What the log says where it did not work. */
const UNKNOWN = "pixi: the agent does not know that it is talked with";

/** How long the switch may take before a talk begins without it, and how long until it is tried again. */
const SETS_MS = 3_000;
const AGAIN_MS = 2_000;

/** Who talks with which agent. */
export type Talked = { readonly session: SessionId; readonly conversation: ConversationKey; readonly person: PersonId };

/** Runs server code of its own, whose context ends once `during` does. */
export type Part = (fn: (ctx: Ctx<PiRoamPrincipal>) => Promise<void>, during: AbortSignal) => Promise<void>;

/**
 * Turns the instructions on for the agent of `talked`; resolves once they are, it took too long, or it can't be: the talk goes on
 * without. They go when `during` ends.
 */
export async function speakAs(
	door: SpeechDoor | undefined,
	talked: Talked,
	part: Part,
	during: AbortSignal,
	ctx: Ctx,
): Promise<void> {
	if (during.aborted) return;
	const isOn = door?.speaking === undefined ? sets(talked, during, ctx) : holds(door, talked, part, during, ctx);
	const ends = new Promise<void>((resolve) => during.addEventListener("abort", () => resolve(), { once: true }));
	await Promise.race([isOn, ends, sleep(SETS_MS, ctx).catch(() => {})]);
}

/** Has the door hold it until `during` ends; resolves once it is held, or won't be. */
function holds(door: SpeechDoor, talked: Talked, part: Part, during: AbortSignal, ctx: Ctx): Promise<void> {
	const isOn = Promise.withResolvers<void>();
	void part(async (own) => {
		const release = await door.speaking!(talked, own);
		isOn.resolve();
		await untilAborted(own).finally(release);
	}, during)
		.catch((error) => {
			if (!during.aborted) reportWarning(`${UNKNOWN}: ${String(error)}`, ctx);
		})
		.finally(isOn.resolve);
	return isOn.promise;
}

/** Sets the switch itself, and again whenever it is off, until `during` ends; resolves once it is set. */
async function sets({ session, conversation }: Talked, during: AbortSignal, ctx: Ctx): Promise<void> {
	const isOn = Promise.withResolvers<void>();
	const ends = new Promise<"ends">((resolve) => {
		if (during.aborted) resolve("ends");
		during.addEventListener("abort", () => resolve("ends"), { once: true });
	});
	const keep = async () => {
		for (let isTold = false; !during.aborted; ) {
			try {
				const held = await ctx.get(VoiceMode, { session, conversation });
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
				if (!isTold) reportWarning(`${UNKNOWN}: ${String(error)}`, ctx);
				isTold = true;
				await Promise.race([ends, sleep(AGAIN_MS, ctx).catch(() => {})]);
			}
		}
	};
	void keep();
	await isOn.promise;
}
