// What he shows of the session's work.

import assert from "node:assert/strict";
import { it } from "node:test";
import { workOf } from "../work.ts";

it("shows what a tool's name says it does, a yes that is waited for before all else", () => {
	const tools = (...names: string[]) =>
		workOf({ kind: "busy", work: { startedAt: 0 as never, rounds: 1, step: { kind: "tools", names } } });
	assert.deepEqual(
		["read", "grep", "write", "edit", "bash", "codemode", "pi__things__workspace__ask_elevation"].map((name) =>
			tools(name),
		),
		["read", "read", "write", "write", "run", "run", "wait"],
	);
	assert.equal(tools("bash", "ask_user"), "wait");
	assert.equal(workOf({ kind: "busy" }), "think");
	assert.equal(workOf({ kind: "idle" }), undefined);
	assert.equal(workOf(undefined), undefined);
});
