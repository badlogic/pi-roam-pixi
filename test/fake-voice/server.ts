// A stand-in for the Voice mode plugin (after the game lab's): its door (registry `door`, version 1), with nothing behind it but
// what the test says (`globalThis.fakeVoice`, `fake-voice.ts`).

import { bool, type Ctx, contribute, defineFacet, untilAborted } from "@earendil-works/pi-roam/v1";
import type { SpeechDoor } from "../../voice-door.ts";
import type { FakeVoice } from "../fake-voice.ts";
import { voicePlugin } from "./plugin.ts";

const Doors = voicePlugin.registry<SpeechDoor, SpeechDoor | undefined>("door", { version: 1 });
const Listening = voicePlugin.local("listening", { version: 1, params: {}, members: { on: bool() } });
const fake = () => (globalThis as unknown as { fakeVoice: FakeVoice }).fakeVoice;

export default defineFacet((host) => {
	host.serve(Doors, { compose: (table) => table[0]?.value });
	host.serve(Listening, (_params, self) => {
		const on = self.writable(fake().page);
		self.onLive(async (ctx) => {
			const changed = () => on.set(fake().page);
			fake().changed.add(changed);
			await untilAborted(ctx).finally(() => fake().changed.delete(changed));
		});
		return { on: self.derive([on], ([value]) => value) };
	});
	const door: SpeechDoor = {
		// As it is with 0.4.0: not there.
		get watching() {
			return fake().watches ? async (_at: object, ctx: Ctx) => (await ctx.get(Listening, {})).on : undefined;
		},
		get speaking() {
			if (fake().speaking === "missing") return undefined;
			return async (at: object, ctx: Ctx) => {
				const ends = ctx.abortSignal;
				if (ends === undefined) throw new Error("it needs a ctx that ends with its caller");
				fake().asked.push(at);
				if (fake().speaking === "refuses") throw new Error("this person may not send to the session's agent");
				const hold = { ...at };
				const release = () => void fake().held.delete(hold);
				ends.addEventListener("abort", release, { once: true });
				if (fake().speaking === "hangs") await new Promise(() => {});
				fake().held.add(hold);
				return release;
			};
		},
		at: async () => "a speech service",
		look: async () => ({ state: fake().state }),
		room: async (_speech, room, person) => {
			if (fake().state !== "ready") return undefined;
			fake().rooms.push({ room, person });
			return new WebSocket(fake().url);
		},
	};
	contribute(host, voicePlugin.id("door-here"), (self) => {
		self.contribute(Doors, door);
	});
});
