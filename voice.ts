// He reads aloud what stands in his bubble, outside a talk: the Voice mode plugin's door does it (`say`), his body plays it.

import {
	type Ctx,
	type PersonId,
	type PiRoamPrincipal,
	reportWarning,
	type SessionId,
	untilAborted,
} from "@earendil-works/pi-roam/v1";
import type { DoorNow } from "./voice-door.ts";

/** Hears him; `play` is another piece at `rate` samples a second, `hush` ends it at once. */
export type Ears = { play(rate: number, samples: Uint8Array): void; hush(): void };

/** Runs server code of its own, whose context ends once `during` does. */
export type Part = (fn: (ctx: Ctx<PiRoamPrincipal>) => Promise<void>, during: AbortSignal) => Promise<void>;

/** The longest he reads aloud of one text. */
export const SPOKEN_MAX = 700;

/** What he needs to be heard. */
export type VoiceDeps = {
	readonly door: DoorNow;
	readonly session: SessionId;
	readonly person: PersonId;
	readonly ears: Ears;
	readonly part: Part;
	/** It didn't work. */
	failed(error: unknown): void;
};

/** The voice of one creature that is out. */
export class Voice {
	readonly #deps: VoiceDeps;
	#saying: AbortController | undefined;

	constructor(deps: VoiceDeps) {
		this.#deps = deps;
	}

	/** Says `markdown`, in place of what he was saying. Without speech here nothing happens. */
	say(markdown: string): void {
		this.stop();
		const saying = new AbortController();
		this.#saying = saying;
		const { door, session, person, ears, part, failed } = this.#deps;
		// What comes late from a text he was stopped in is dropped.
		const play: Ears["play"] = (rate, samples) => !saying.signal.aborted && ears.play(rate, samples);
		const hush = () => !saying.signal.aborted && ears.hush();
		void part(async (own) => {
			const stop = await door()?.say?.({ session, person, markdown, most: SPOKEN_MAX, play, hush }, own);
			if (stop !== undefined) await untilAborted(own).finally(stop);
		}, saying.signal).catch((error) => !saying.signal.aborted && failed(error));
	}

	/** Quiet, at once. */
	stop(): void {
		if (this.#saying === undefined) return;
		this.#saying.abort();
		this.#saying = undefined;
		this.#deps.ears.hush();
	}
}

/** Writes down why he said nothing. */
export function reportSilence(error: unknown, ctx: Ctx): void {
	if (ctx.abortSignal?.aborted !== true) reportWarning(`pixi: he could not say it aloud: ${String(error)}`, ctx);
}
