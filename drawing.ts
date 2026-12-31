// His drawing in here: the program's own code as WebAssembly (`body/wasm`, built by `npm run drawing`), so what is seen in Pi is
// what stands on the desktop. Used on the server (to check a look), by the agents' tools and on the page. Pure of all three.

import type { LookData } from "./looks.ts";

/** His poses, by the number the drawing knows them by: moods first, then what he does. */
export const POSES = [
	"calm",
	"happy",
	"love",
	"sad",
	"angry",
	"surprised",
	"sleepy",
	"think",
	"sleep",
	"walk",
	"sit",
	"held",
	"fall",
	"cling",
	"dizzy",
	"wave",
	"habit",
	"listens",
	"hears",
	"speaks",
] as const;

/** One of his poses. */
export type Pose = (typeof POSES)[number];

/** A moment of him: his pose, how many seconds into it, where he looks (each -1 to 1), how far his eyes are shut by a blink. */
export type Moment = {
	readonly pose: Pose;
	readonly t: number;
	readonly look?: readonly [number, number];
	readonly blink?: number;
};

/** What the module exports (`body/wasm/src/lib.rs`). */
type Exports = {
	readonly memory: WebAssembly.Memory;
	room(size: number): number;
	wear(known: number): number;
	said(): number;
	draw(pose: number, t: number, x: number, y: number, blink: number, side: number, glide: number): number;
};

/** One drawing of him, wearing one look at a time. */
export class Drawing {
	readonly #module: Exports;

	private constructor(module: Exports) {
		this.#module = module;
	}

	static async load(bytes: BufferSource): Promise<Drawing> {
		const { instance } = await WebAssembly.instantiate(bytes);
		// Our own module: its exports are those of its source.
		return new Drawing(instance.exports as unknown as Exports);
	}

	/** Puts on a finished look; what is wrong with it, `undefined` when he has it on. `known`: it was checked before. */
	wear(look: LookData, known = false): string | undefined {
		const text = new TextEncoder().encode(JSON.stringify(look));
		const at = this.#module.room(text.length);
		new Uint8Array(this.#module.memory.buffer, at, text.length).set(text);
		const said = this.#module.wear(known ? 1 : 0);
		if (said === 0) return undefined;
		return new TextDecoder().decode(new Uint8Array(this.#module.memory.buffer, this.#module.said(), said));
	}

	/**
	 * Him in the look he has on, `side` pixels each way: red, green, blue and alpha, valid until the next call. `glide`: he
	 * goes a step from the pose before towards this one, instead of being there at once.
	 */
	draw(
		{ pose, t, look: [x, y] = [0, 0], blink = 0 }: Moment,
		side: number,
		glide = false,
	): Uint8ClampedArray<ArrayBuffer> {
		const at = this.#module.draw(POSES.indexOf(pose), t, x, y, blink, side, glide ? 1 : 0);
		if (at === 0) throw new Error("he has no look on");
		return new Uint8ClampedArray(this.#module.memory.buffer as ArrayBuffer, at, side * side * 4);
	}
}
