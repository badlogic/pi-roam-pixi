// Frames put back together from any pieces, and what a broken stream does.

import assert from "node:assert/strict";
import { it } from "node:test";
import { Decoder, encode, type Frame, KIND } from "../protocol.ts";

it("reads frames however they are cut", () => {
	const bytes = Buffer.concat([encode(KIND.answer, 7, { a: "ä" }), encode(KIND.event, 0, { event: "clicked" })]);
	for (const size of [1, 3, 10, bytes.length]) {
		const frames: Frame[] = [];
		const decoder = new Decoder((frame) => frames.push(frame));
		for (let at = 0; at < bytes.length; at += size) decoder.push(bytes.subarray(at, at + size));
		assert.deepEqual(frames, [
			{ kind: KIND.answer, id: 7, body: { a: "ä" } },
			{ kind: KIND.event, id: 0, body: { event: "clicked" } },
		]);
	}
});

it("refuses a frame out of bounds", () => {
	const decoder = new Decoder(() => {});
	assert.throws(() => decoder.push(Uint8Array.of(255, 255, 255, 255, 1)), /a frame of/);
});
