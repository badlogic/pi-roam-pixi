// His page in Pi, in a real browser: he is drawn, dressed and taken in there. Runs only with `CHROMIUM_BIN`; `PIXI_SHOTS`
// names a folder for a picture of it.

import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { it } from "node:test";
import { BACKGROUND_CONTEXT as context, type SessionId } from "@earendil-works/pi-roam/v1";
import type { OpenedPage } from "@earendil-works/pi-roam/v1/testing";
import { FAKE_VOICE, speechServer } from "./fake-voice.ts";
import { hand, script, shown, TOOLS, World } from "./world.ts";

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
		timeout: 90_000,
	},
	async () => {
		const speech = await speechServer();
		const { world, page } = await World.withPage(false, [FAKE_VOICE]);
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
			await has('[data-pixi-aloud="ready"]');
			await browser.click("[data-pixi-converse]");
			await has('[data-pixi-converse="listening"]');
			await has('[data-pixi-switch="mic"]');
			await pause(300);
			await shoot(page, "converses");
			await browser.click("[data-pixi-converse]");
			await has('[data-pixi-converse="off"]');
			await browser.click("[data-pixi-aloud]");
			for (let left = 50; !(await world.read(session, async (read) => read.speaks.value)); left--) {
				assert.ok(left > 0, "he speaks from now on");
				await pause(100);
			}
			await pause(400);
			await shoot(page, "speaks");
			await hand({ hidden: true });
			await shown(({ at }) => at === null, "lost from sight");
			await browser.evaluate(
				"window.went = []; new MutationObserver(() => window.went.push(document.querySelector('[data-pixi-where]')?.dataset.pixiWhere)).observe(document.body, { subtree: true, attributes: true, childList: true, characterData: true })",
			);
			await browser.click("[data-pixi-bring]");
			await browser.wait('window.went.includes("away") && window.went.at(-1) === "here"');
			await shown(({ at }) => at !== null, "brought back");
			await says("He is on This device's desktop");
			await browser.click("[data-pixi-out]");
			await says("Pixi is in.");
			await page.open(`/at/w/${session}/t/${creature}/settings`);
			await pause(2500);
			await shoot(page, "settings");
			assert.deepEqual(browser.errors, []);
		} finally {
			speech.close();
			await page.close(context);
		}
	},
);

const PIXI = "badlogic.pixi.creature";

for (const phone of [false, true])
	it(
		`makes a session with him in it by every way there is to a new one, on a ${phone ? "phone" : "desktop"}`,
		{ skip: SKIP, timeout: 90_000 },
		async () => {
			const { world, page } = await World.withPage(phone);
			try {
				const { browser } = page;
				const project = await world.project("Garden");
				const ordinary = await world.session(["Hello."]);
				const size = phone ? "phone" : "desktop";
				const has = (selector: string) =>
					browser.wait(`document.querySelector(${JSON.stringify(selector)}) !== null`);
				const press = async (selector: string) => {
					await has(selector);
					// What shows only below the pointer has it there first.
					const { x, y, width, height } = await browser.box(selector);
					if (!phone)
						await browser.call("Input.dispatchMouseEvent", {
							type: "mouseMoved",
							x: x + width / 2,
							y: y + height / 2,
						});
					await browser.settled(selector);
					await browser.click(selector);
				};
				/** The page at `place`, its sidebar there to press. */
				const sidebar = async (place: string) => {
					await page.open(`/at/w/${place}?app=pi.coding.app`);
					if (phone) {
						await press("[data-coding-rail-open]");
						await browser.settled("[data-coding-drawer]");
					}
				};
				/** He is shown in a session, made at `parent` and the only one more; answers it. */
				const made = async (way: string, inIt?: string) => {
					await browser.wait('location.pathname.includes("/~thing/")');
					await has("[data-pixi-stage][data-pixi-drawn]");
					await pause(700);
					await shoot(page, `${size}-${way}-made`);
					const session = await browser.evaluate<string>(
						"location.pathname.split(/\\/(?:-\\/)?~thing/)[0].split('/').at(-1)",
					);
					if (inIt === undefined) assert.notEqual(session, ordinary, way);
					else assert.equal(session, inIt, way);
					const here = await world.where(session as SessionId, ({ kind }) => kind === "here", way);
					assert.equal(here.kind, "here", way);
					assert.deepEqual(browser.errors, [], way);
					return session;
				};

				await sidebar(world.pi);
				await press("[data-coding-new-more]");
				await has("[data-coding-new-menu]");
				await pause(500);
				await shoot(page, `${size}-new-menu`);
				const entries = await browser.evaluate<string[]>(
					"[...document.querySelectorAll('[data-coding-new-menu] [data-coding-new-entry]')].map((e) => e.textContent.trim())",
				);
				console.log(size, "⋯ beside New:", entries.join(" | "));
				// Pi puts its own two first; a plugin's come after them.
				assert.deepEqual(entries.slice(0, 3), ["New session", "New project…", "New Pixi session"]);
				await press(`[data-coding-new-entry="${PIXI}"]`);
				await made("new-menu");

				await sidebar(world.pi);
				await press("[data-coding-new-more]");
				await press('[data-coding-new-entry="any"]');
				await has(`[data-things-make="${PIXI}"]`);
				await pause(500);
				await shoot(page, `${size}-new-in-global`);
				await press(`[data-things-make="${PIXI}"]`);
				await made("new-in-global");

				await sidebar(world.pi);
				if (phone) await press('[data-coding-drawer] [data-coding-more][aria-label*="Garden"]');
				else {
					await has(`[data-coding-row="${project}"]`);
					const { x, y } = await browser.box(`[data-coding-row="${project}"]`);
					for (const type of ["mousePressed", "mouseReleased"])
						await browser.call("Input.dispatchMouseEvent", {
							type,
							x: x + 40,
							y: y + 10,
							button: "right",
							clickCount: 1,
						});
				}
				await has('[data-coding-action="badlogic.pixi.new-session"]');
				await pause(500);
				await shoot(page, `${size}-project-menu`);
				await press('[data-coding-action="badlogic.pixi.new-session"]');
				const below = await made("project-menu");
				assert.equal(await world.parentOf(below as SessionId), project);

				await page.open(`/at/w/${ordinary}?app=pi.coding.app`);
				await press("[data-coding-add]");
				await has("[data-coding-add-menu]");
				await pause(500);
				await shoot(page, `${size}-in-a-session-menu`);
				await press("[data-coding-add-new]");
				await has(`[data-things-make="${PIXI}"]`);
				await pause(500);
				await shoot(page, `${size}-in-a-session`);
				await press(`[data-things-make="${PIXI}"]`);
				await made("in-a-session", ordinary);
			} finally {
				await page.close(context);
			}
		},
	);

it("makes one from the command menu", { skip: SKIP, timeout: 90_000 }, async () => {
	const { world, page } = await World.withPage();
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
		await browser.wait('document.querySelector("[data-pixi-stage][data-pixi-drawn]") !== null');
		assert.deepEqual(browser.errors, []);
	} finally {
		await page.close(context);
	}
});

for (const phone of [false, true])
	it(
		`asks which computer where the usual one has no desktop, on a ${phone ? "phone" : "desktop"}; cancelled, nothing is made`,
		{ skip: SKIP, timeout: 90_000 },
		async () => {
			const { world, page } = await World.withPage(phone);
			try {
				const { browser } = page;
				const size = phone ? "phone" : "desktop";
				const device = await world.usuallyOnABox({ Laptop: "macos", "Doom Slayer": "windows" });
				const has = (selector: string) =>
					browser.wait(`document.querySelector(${JSON.stringify(selector)}) !== null`);
				const ask = async () => {
					await page.open(`/at/w/${world.pi}?app=pi.coding.app`);
					if (phone) {
						await has("[data-coding-rail-open]");
						await browser.click("[data-coding-rail-open]");
						await browser.settled("[data-coding-drawer]");
					}
					await has("[data-coding-new-more]");
					await browser.click("[data-coding-new-more]");
					await has(`[data-coding-new-entry="${PIXI}"]`);
					await browser.settled(`[data-coding-new-entry="${PIXI}"]`);
					await browser.click(`[data-coding-new-entry="${PIXI}"]`);
					await has("[data-pixi-machines]");
					await pause(600);
				};
				const rows = () =>
					browser.evaluate<number>(
						"document.querySelectorAll('[data-coding-rail-scroll] [data-coding-row]').length",
					);
				await ask();
				await shoot(page, `${size}-which-computer`);
				const offered = await browser.evaluate<string[]>(
					"[...document.querySelectorAll('[data-pixi-machine]')].map((e) => e.textContent + (e.matches(':disabled, [aria-disabled=true]') || e.querySelector(':disabled') ? ' (not to press)' : ''))",
				);
				console.log(size, offered.join(" | "));
				assert.equal(offered.length, 3);
				assert.equal(offered.filter((text) => /offline/.test(text) && /not to press/.test(text)).length, 2);
				await browser.back();
				await browser.wait('document.querySelector("[data-pixi-machines]") === null');
				await pause(500);
				assert.equal(await rows(), 0, "nothing was made");
				await ask();
				await browser.click(`[data-pixi-machine="${device}"]`);
				await browser.wait('location.pathname.includes("/~thing/")');
				await has("[data-pixi-stage][data-pixi-drawn]");
				const session = await browser.evaluate<string>("location.pathname.split('/')[3]");
				const here = await world.where(session as SessionId, ({ kind }) => kind === "here", "there");
				assert.equal(here.machine, "This device");
				assert.deepEqual(browser.errors, []);
			} finally {
				await page.close(context);
			}
		},
	);
