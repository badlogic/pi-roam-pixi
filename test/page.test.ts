// His page in Pi, in a real browser: where he is, and taken in by its button. Runs only with `CHROMIUM_BIN`; `PIXI_SHOTS`
// names a folder for a picture of it.

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { it } from "node:test";
import { BACKGROUND_CONTEXT as context, idOf, ThingsList, until, type WorkspaceId } from "@earendil-works/pi-roam/v1";
import { CreatureKind } from "../contract.ts";
import { script, TOOLS, World } from "./world.ts";

const SKIP = process.env.CHROMIUM_BIN === undefined ? "no CHROMIUM_BIN" : false;

it("says where he is and takes him in", { skip: SKIP, timeout: 300_000 }, async () => {
	const { world, page } = await World.withPage(1100, 700);
	try {
		const { browser } = page;
		const session = await world.session([script(`await ${TOOLS}come({}); return "ok"`), "He is out."]);
		await world.say(session, "Let Pixi out");
		await world.where(session, ({ kind }) => kind === "here", "he is here");
		const workspace = session as unknown as WorkspaceId;
		const creature = await world.as(async (ctx) => {
			const held = await ctx.get(ThingsList, { workspace, kind: CreatureKind.name, from: "here" });
			const { rows } = await until(held.list, (list) => list.rows.length > 0, ctx);
			return idOf(CreatureKind, rows[0]!)!;
		});
		await page.open(`/at/w/${session}/t/${creature}?app=pi.coding.app`);
		const says = (words: string) =>
			browser.wait(`document.querySelector("[data-pixi-where]")?.textContent.includes(${JSON.stringify(words)})`);
		await says("He is on This device's desktop");
		if (process.env.PIXI_SHOTS !== undefined) {
			const { data } = (await browser.call("Page.captureScreenshot", { format: "png" })) as { data: string };
			await writeFile(join(process.env.PIXI_SHOTS, "pixi-page.png"), Buffer.from(data, "base64"));
		}
		await browser.click("[data-pixi-out]");
		await says("Pixi is in.");
		assert.deepEqual(browser.errors, []);
	} finally {
		await page.close(context);
	}
});
