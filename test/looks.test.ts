// How a look is put together from a ready one and what was changed on it.

import assert from "node:assert/strict";
import { it } from "node:test";
import { finished, lay } from "../looks.ts";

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
