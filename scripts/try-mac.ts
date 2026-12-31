// For working on him on a Mac: a test Pi of its own there with this plugin and a scripted agent, and his real program on
// the real desktop. It needs `PIXI_BODY_MACOS`, takes pictures of his own windows alone, and ends by itself.
//   node --import @earendil-works/pi-roam/v1/testing/register scripts/try-mac.ts FOLDER

import { execFileSync } from "node:child_process";
import { READY } from "../looks.ts";
import { isPixis, script, TOOLS, World } from "../test/world.ts";

const folder = process.argv[2]!;
const program = process.env.PIXI_BODY_MACOS!;
const world = await World.open();
process.env.PIXI_BODY_MACOS = program;
const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));
const shoot = (name: string) => {
	const pid = execFileSync("pgrep", ["-n", "-f", "badlogic.pixi/.*/pixi"], { encoding: "utf8" }).trim();
	const windows = execFileSync(`${folder}/wins`, [pid], { encoding: "utf8" }).trim().split("\n");
	for (const line of windows) {
		const [id, level] = line.split(" ");
		execFileSync("screencapture", ["-x", "-o", "-l", id!, `${folder}/try-${name}-${level}.png`]);
	}
};
const session = await world.session([
	script(`await ${TOOLS}come({}); return "ok"`),
	"Out.",
	script(
		`const seen = await ${TOOLS}look({}); const { on } = await ${TOOLS}go({ window: String(seen.windows[0].window) }); ` +
			`await ${TOOLS}mood({ mood: "happy", seconds: 20 }); await ${TOOLS}say({ text: "Up here. This one is " + seen.windows[0].app + "." }); ` +
			"return { machine: seen.machine, hidden: seen.hidden, windows: seen.windows.length, on: on && on.app };",
	),
	"Done.",
]);
const start = Date.now();
await world.say(session, "Let Pixi out");
console.log("here after", Date.now() - start, "ms", await world.where(session, ({ kind }) => kind === "here" || kind === "stuck", "here"));
await pause(3000);
await world.say(session, "Go to the front window and say its name");
const entries = await world.entries(session, (all) => JSON.stringify(all.at(-1)?.model).includes("Done."), "the turn");
console.log(JSON.stringify(entries.at(-2)?.model).slice(0, 400), entries.filter(isPixis).length);
shoot("said");
for (const look of READY.keys()) {
	const since = Date.now();
	await world.edit(session, (edit, ctx) => edit.wear({ look, changes: {} }, ctx));
	console.log(look, "asked for in", Date.now() - since, "ms");
	await pause(2500);
	shoot(look);
}
await world.setOut(session, false);
await world.where(session, ({ kind }) => kind === "away", "in");
await pause(500);
console.log("left behind:", execFileSync("sh", ["-c", "pgrep -fl 'badlogic.pixi/.*/pixi' || echo nothing"], { encoding: "utf8" }).trim());
console.log("errors:", await world.close());
