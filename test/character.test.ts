// What the agent reads of who it is where a Pixi lives.

import assert from "node:assert/strict";
import { it } from "node:test";
import { characterText } from "../character.ts";

it("is dry by itself, coloured by his look, and as talkative as he is set to", () => {
	const monday = characterText("Tired, dry, resigned. Helps anyway.", "normal");
	assert.match(monday, /dry and observant.*wins where the two differ: "Tired, dry, resigned/);
	assert.match(monday, /worth interrupting someone for/);
	assert.match(characterText("", "quiet"), /He is quiet: answer in as few words/);
	assert.doesNotMatch(characterText("", "quiet"), /manner of his own/);
});

it("can always be talked to, and does everything himself as people see it", () => {
	const text = characterText(undefined, "normal");
	for (const part of [
		/runs in a subagent in the background/,
		/in the first person/,
		/unless they ask how you work/,
		/a screenshot only where/,
		/'Install as app'/,
	])
		assert.match(text, part);
});
