// Where a new Pixi session works.

import assert from "node:assert/strict";
import { it } from "node:test";
import type { MachineId } from "@earendil-works/pi-roam/v1/environments";
import { whereTo } from "../desktop-choice.ts";
import type { FoundSystem } from "../own.ts";

const row = (name: string, more: object = {}) => ({
	machine: name as MachineId,
	name,
	sortName: name,
	access: "use" as const,
	agentsWork: true,
	status: "ready" as const,
	...more,
});
const on = (name: string, system: FoundSystem, isOffline = false) => ({
	machine: name as MachineId,
	system,
	isOffline,
});
const LINUX = on("box", "none");

it("keeps to the usual machine where he can be seen there, or nobody knows yet", () => {
	const systems = [on("mac", "macos"), on("pc", "windows")];
	for (const usual of ["desktop", "unknown"] as const)
		assert.deepEqual(whereTo([row("mac"), row("pc")], { usual, systems }), { kind: "usual" });
});

it("takes the one computer there is, and asks among several", () => {
	const usual = "none";
	const mac = { machine: "mac", name: "mac", system: "macos", isOffline: false };
	const pc = { machine: "pc", name: "pc", system: "windows", isOffline: true };
	const rows = [row("box"), row("mac"), row("pc")];
	assert.deepEqual(whereTo(rows, { usual, systems: [LINUX, on("mac", "macos"), on("pc", "unknown", true)] }), {
		kind: "one",
		desktop: mac,
	});
	assert.deepEqual(whereTo(rows, { usual, systems: [LINUX, on("mac", "macos"), on("pc", "windows", true)] }), {
		kind: "ask",
		desktops: [mac, pc],
	});
});

it("shows the only one when it is off, and says when there is none he may use", () => {
	const usual = "none";
	const systems = [LINUX, on("mac", "macos", true)];
	assert.equal(whereTo([row("box"), row("mac")], { usual, systems }).kind, "ask");
	assert.equal(whereTo([row("box")], { usual, systems: [LINUX] }).kind, "none");
	for (const more of [{ access: "read" }, { agentsWork: false }])
		assert.equal(whereTo([row("mac", more)], { usual, systems }).kind, "none");
});
