// What the agent reads of who it is where a Pixi lives.

import assert from "node:assert/strict";
import { it } from "node:test";
import { characterText } from "../character.ts";
import { DEFAULT, FRESH, inherited, PERSONALITY_MAX, rewritten, told, undone } from "../personality.ts";

it("talks as its person wrote it, whatever its look, and as much as it is set to", () => {
	const text = characterText("Like a pirate, but polite.", "normal");
	assert.match(text, /<personality>\nLike a pirate, but polite\.\n<\/personality>/);
	assert.match(text, /facts, numbers and warnings are clear and complete/);
	assert.match(text, /worth interrupting someone for/);
	assert.match(characterText("x", "quiet"), /He is quiet: answer in as few words/);
	assert.doesNotMatch(characterText("", "normal"), /personality/, "no manner at all");
});

it("is rewritten whole, goes back step by step, and to the one he came with", () => {
	let kept = FRESH;
	assert.deepEqual(told(kept), { text: DEFAULT, isDefault: true, before: 0 });
	kept = rewritten(kept, "Meaner.");
	assert.equal(rewritten(kept, "Meaner."), kept, "the same again is no change");
	kept = rewritten(kept, "");
	assert.deepEqual(told(kept), { text: "", isDefault: false, before: 2 });
	kept = rewritten(kept, null);
	assert.deepEqual(told(kept), { text: DEFAULT, isDefault: true, before: 3 });
	assert.equal(told(undone(undone(kept)!)!).text, "Meaner.");
	assert.equal(undone(FRESH), undefined);
	assert.equal(told(rewritten(FRESH, DEFAULT)).isDefault, true);
	for (let i = 0; i < 50; i++) kept = rewritten(kept, `${i}`);
	assert.equal(told(kept).before, 20);
	assert.ok(DEFAULT.length <= PERSONALITY_MAX);
});

it("was his look's once: what people told him about it is his from now on", () => {
	assert.equal(told(inherited({ speaks: "No jokes." })).text, "No jokes.");
	assert.equal(told(inherited({ colours: { red: "#fff" } })).isDefault, true);
});

it("can always be talked to, and does everything himself as people see it", () => {
	const text = characterText("", "normal");
	for (const part of [
		/runs in a subagent in the background/,
		/in the first person/,
		/unless they ask how you work/,
		/a screenshot only where/,
		/'Install as app'/,
	])
		assert.match(text, part);
});
