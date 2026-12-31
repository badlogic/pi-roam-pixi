// His look lives in Global and opens beside a conversation, in a real browser. Runs only with `CHROMIUM_BIN`.

import assert from "node:assert/strict";
import { it } from "node:test";
import { BACKGROUND_CONTEXT as context } from "@earendil-works/pi-roam/v1";
import { script, World } from "./world.ts";

const SKIP = process.env.CHROMIUM_BIN === undefined ? "no CHROMIUM_BIN" : false;

/** Opens his look from an agent's script, found among the things that come down to its session. */
const OPEN = script(
	'const [look] = await tools.pi__things__workspace__things({ kind: "badlogic__pixi__look" }); ' +
		"const { opened } = await tools.pi__things__workspace__open({ thing: look.thing }); return { from: look.from, may: look.may, opened };",
);

it("opens beside the conversation when the agent shows it", { skip: SKIP, timeout: 300_000 }, async () => {
	const { world, page } = await World.withPage(1300, 800);
	try {
		const { browser } = page;
		const session = await world.session([OPEN, "There he is."]);
		await page.open(`/at/w/${session}?app=pi.coding.app`);
		await world.say(session, "Show me how Pixi looks");
		const entries = await world.entries(
			session,
			(all) => JSON.stringify(all.at(-1)?.model).includes("There he is"),
			"the turn",
		);
		console.log(JSON.stringify(entries.at(-2)?.model).slice(0, 400));
		await browser.wait(`document.querySelector("[data-pixi-look]") !== null`);
		await browser.wait(`document.body.textContent.includes("There he is.")`);
		assert.deepEqual(browser.errors, []);
	} finally {
		await page.close(context);
	}
});
