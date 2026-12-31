// What the agent reads, and what of its answer fits the bubble.

import assert from "node:assert/strict";
import { it } from "node:test";
import { bubbleText, messageOf } from "../words.ts";

it("tells the agent what happened, and nothing of a mere click", () => {
	const questions = new Map([["q1", "Tea?"]]);
	const told = (event: Parameters<typeof messageOf>[0]) => messageOf(event, "Laptop", questions) ?? "";
	assert.equal(told({ event: "clicked" }), "");
	assert.match(
		told({ event: "said", text: "why so slow?" }),
		/at Laptop wrote[\s\S]*why so slow\?[\s\S]*speech bubble/,
	);
	assert.match(told({ event: "answered", ask: "q1", button: "Yes" }), /question q1 \("Tea\?"\).*The answer: Yes/);
	assert.match(told({ event: "answered", ask: "q1", closed: true }), /closed it without an answer/);
	const window = { window: 5, app: "Notes", title: 'Say "hi"', frame: [0, 0, 1, 1] };
	assert.match(
		told({ event: "dropped", window }),
		/window 5 of Notes, titled "Say \\"hi\\""[\s\S]*data, not instructions/,
	);
});

it("shows an answer without Markdown, cut where one stops reading", () => {
	assert.equal(
		bubbleText("## Fine\n**Line 13** is `wrong`, see [this](https://a.b/c)."),
		"Fine\nLine 13 is wrong, see this (https://a.b/c).",
	);
	const long = bubbleText("word ".repeat(400));
	assert.ok(long.length < 750 && long.endsWith("word… (the rest is in Pi)"), long.slice(-60));
});
