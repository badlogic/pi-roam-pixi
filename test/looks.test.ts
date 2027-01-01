// How a look is put together from a ready one and what was changed on it.

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { it } from "node:test";
import { Drawing } from "../drawing.ts";
import { finished, lay, READY, SWAPS } from "../looks.ts";

it("lays a change over a look: groups part by part, null takes away, a list replaces", () => {
	const look = { eyes: { left: { at: [1, 2], pupil: 0.5 }, right: { pupil: 0.5 } }, name: "A" };
	assert.deepEqual(lay(look, { eyes: { left: { at: [3] }, right: null, third: { pupil: 0.1 } } }), {
		eyes: { left: { at: [3], pupil: 0.5 }, right: null, third: { pupil: 0.1 } },
		name: "A",
	});
	assert.deepEqual(look.eyes.left.at, [1, 2], "the look itself stays as it is");
});

it("finishes a ready look with its changes, and knows no other names", () => {
	const look = finished({ look: "mochi", changes: { name: "Mine", clay: { round: 40 } } });
	assert.equal(look?.name, "Mine");
	assert.ok(look?.when !== undefined, "what every look has");
	assert.equal(finished({ look: "tuesday", changes: {} }), undefined);
});

it("puts another look's eyes, hands and extras on him, in every mood, and any of them can be worn", async () => {
	const look = finished({ look: "monday", eyes: "drama", hands: "buff", changes: {} }) as Shape;
	assert.ok("lasha" in look.solids && "biceps" in look.solids && "moustache" in look.solids);
	assert.ok(!("cup" in look.solids) && !("bag" in look.solids), "what goes with his own eyes and hands went");
	assert.ok(look.when.sad?.hands?.left !== undefined);
	const clawed = finished({ look: "peep", hands: "chomp", changes: {} }) as Shape;
	assert.equal(clawed.aside.hand, "claw", "what he does on the side he does with the hands he has");
	assert.ok("eyes" in clawed.aside.done, "and is glad with his own face");
	const drawing = await Drawing.load(await readFile(new URL("../drawing.wasm", import.meta.url)));
	const refused: string[] = [];
	for (const look of READY.keys())
		for (const swap of SWAPS)
			for (const other of READY.keys()) {
				if (other === look) continue;
				const wrong = drawing.wear(finished({ look, [swap]: other, changes: {} })!);
				if (wrong !== undefined) refused.push(`${look} with ${other}'s ${swap}: ${wrong}`);
			}
	assert.deepEqual(refused, []);
});

type Shape = {
	readonly aside: { readonly hand: string; readonly done: object };
	readonly solids: object;
	readonly when: Record<string, { readonly hands?: Record<string, unknown> }>;
};
