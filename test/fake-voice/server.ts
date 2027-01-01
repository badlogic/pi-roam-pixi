// A stand-in for the Voice mode plugin: its door (registry `door`, version 1), with nothing behind it but what the test says
// (`globalThis.fakeVoice`, `fake-voice.ts`).

import { bool, contribute, defineFacet, untilAborted } from "@earendil-works/pi-roam/v1";
import type { SpeechDoor, Talk } from "../../voice-door.ts";
import type { FakeSaying, FakeTalk, FakeVoice } from "../fake-voice.ts";
import { voicePlugin } from "./plugin.ts";

const Doors = voicePlugin.registry<SpeechDoor, SpeechDoor | undefined>("door", { version: 1 });
const Listening = voicePlugin.local("listening", { version: 1, params: {}, members: { on: bool() } });
const fake = () => (globalThis as unknown as { fakeVoice: FakeVoice }).fakeVoice;

const runTalk: NonNullable<SpeechDoor["talk"]> = async (start, ctx) => {
	const ends = ctx.abortSignal;
	if (ends === undefined) throw new Error("it needs a ctx that ends with the talk");
	const talk: FakeTalk = { start, calls: [], heard: 0, isOver: false };
	fake().talks.push(talk);
	ends.addEventListener("abort", () => Object.assign(talk, { isOver: true }), { once: true });
	const { begins } = fake();
	if (begins === "throws") throw new Error("no talk today");
	if (begins === "hangs") await new Promise(() => {});
	if (begins !== "talk") return begins as Exclude<typeof begins, "hangs">;
	const note =
		(name: keyof Talk) =>
		(...given: unknown[]) =>
			void talk.calls.push([name, ...given]);
	return {
		hear: (samples) => {
			talk.heard += samples.length;
		},
		deaf: note("deaf"),
		mute: note("mute"),
		typed: note("typed"),
		say: note("say"),
		cut: note("cut"),
		close: () => {
			talk.isOver = true;
		},
	};
};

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
		get talk() {
			return fake().hasTalk ? runTalk : undefined;
		},
		say: async (what, ctx) => {
			if (fake().page || fake().state !== "ready") return undefined;
			const saying: FakeSaying = { ...what, isStopped: false };
			const stop = () => {
				saying.isStopped = true;
			};
			ctx.abortSignal?.addEventListener("abort", stop, { once: true });
			fake().sayings.push(saying);
			return stop;
		},
		watching: async (_at, ctx) => (await ctx.get(Listening, {})).on,
		at: async () => "a speech service",
		look: async () => ({ state: fake().state }),
		room: async (_speech, room, person) => {
			if (fake().state !== "ready") return undefined;
			fake().rooms.push({ room, person });
			return new WebSocket(fake().url);
		},
	};
	contribute(host, voicePlugin.id("door-here"), (self) => {
		if (fake().hasDoor) self.contribute(Doors, door);
	});
});
