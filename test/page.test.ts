// His page in Pi, in a real browser: he is drawn, dressed and taken in there. Runs only with `CHROMIUM_BIN`; `PIXI_SHOTS`
// names a folder for a picture of it.

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { it } from "node:test";
import { BACKGROUND_CONTEXT as context } from "@earendil-works/pi-roam/v1";
import type { OpenedPage } from "@earendil-works/pi-roam/v1/testing";
import { script, shown, TOOLS, World } from "./world.ts";

const SKIP = process.env.CHROMIUM_BIN === undefined ? "no CHROMIUM_BIN" : false;

/** A picture of the page, where `PIXI_SHOTS` names a folder. */
async function shoot({ browser }: OpenedPage, name: string): Promise<void> {
	if (process.env.PIXI_SHOTS === undefined) return;
	const { data } = (await browser.call("Page.captureScreenshot", { format: "png" })) as { data: string };
	await writeFile(join(process.env.PIXI_SHOTS, `${name}.png`), Buffer.from(data, "base64"));
}

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

it(
	"shows him alive beside the chat, dresses him at once on the desktop too, and takes him in",
	{
		skip: SKIP,
		timeout: 300_000,
	},
	async () => {
		const { world, page } = await World.withPage(1300, 900);
		try {
			const { browser } = page;
			const session = await world.session([script(`await ${TOOLS}come({}); return "ok"`), "He is out."]);
			await world.say(session, "Let Pixi out");
			await world.where(session, ({ kind }) => kind === "here", "he is here");
			const creature = await world.creature(session);
			await page.open(`/at/w/${session}/-/~thing/${creature}?app=pi.coding.app`);
			const has = (selector: string) => browser.wait(`document.querySelector(${JSON.stringify(selector)}) !== null`);
			const says = (words: string) =>
				browser.wait(`document.querySelector("[data-pixi-where]")?.textContent.includes(${JSON.stringify(words)})`);
			await says("He is on This device's desktop");
			await has('[data-pixi-stage][data-pixi-drawn="calm"]');
			await pause(1500);
			await shoot(page, "looks");
			await browser.click('[data-pixi-try="happy"]');
			await has('[data-pixi-stage][data-pixi-drawn="happy"]');
			await browser.click('[data-pixi-look="Monday"]');
			await shown(({ wears }) => wears === "Monday", "Monday on the desktop");
			await has('[data-pixi-look="Monday"][aria-pressed="true"]');
			await browser.click('[data-pixi-tab="eyes"]');
			await pause(1500);
			await browser.click('[data-pixi-look="Drama"]');
			await has('[data-pixi-look="Drama"][aria-pressed="true"]');
			await pause(500);
			await shoot(page, "eyes");
			await browser.click('[data-pixi-tab="colours"]');
			await browser.click('[data-pixi-palette="3"]');
			await has('[data-pixi-palette="3"][aria-pressed="true"]');
			await pause(500);
			await shoot(page, "colours");
			await browser.type("[data-pixi-name]", "Night Monday");
			await browser.click("[data-pixi-save]");
			await browser.click('[data-pixi-tab="looks"]');
			await has('[data-pixi-look="Night Monday"][aria-pressed="true"]');
			await browser.click('[data-pixi-look="Buddy"]');
			await browser.click('[data-pixi-forget="Night Monday"]');
			await pause(300);
			await shoot(page, "forget");
			await browser.click("[data-pixi-forget-yes]");
			await browser.wait(`document.querySelector('[data-pixi-look="Night Monday"]') === null`);
			await browser.click("[data-pixi-out]");
			await says("Pixi is in.");
			await page.open(`/at/w/${session}/t/${creature}/settings`);
			await pause(2500);
			await shoot(page, "settings");
			assert.deepEqual(browser.errors, []);
		} finally {
			await page.close(context);
		}
	},
);

it(
	"makes a session with him in it from the sidebar, and shows him beside its chat on a phone too",
	{
		skip: SKIP,
		timeout: 300_000,
	},
	async () => {
		const { world, page } = await World.withPage(1300, 900);
		try {
			const { browser } = page;
			await world.session([]);
			await page.open(`/at/w/${world.pi}?app=pi.coding.app`);
			await browser.wait("document.querySelector('[data-coding-new]') !== null");
			const press = async (key: string, code: number, modifiers = 0) => {
				for (const type of ["rawKeyDown", "keyUp"])
					await browser.call("Input.dispatchKeyEvent", { type, key, windowsVirtualKeyCode: code, modifiers });
			};
			await press("k", 75, 2);
			await pause(1000);
			await browser.call("Input.insertText", { text: "New Pixi" });
			await pause(1000);
			await shoot(page, "command");
			await press("Enter", 13);
			await browser.wait('location.pathname.includes("/~thing/")');
			await browser.wait(`document.querySelector("[data-pixi-stage][data-pixi-drawn]") !== null`);
			await pause(1500);
			await shoot(page, "new-session");
			await browser.call("Emulation.setDeviceMetricsOverride", {
				width: 390,
				height: 800,
				deviceScaleFactor: 2,
				mobile: true,
			});
			await pause(1500);
			await shoot(page, "phone");
			assert.deepEqual(browser.errors, []);
		} finally {
			await page.close(context);
		}
	},
);
