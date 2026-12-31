// The program of his body: the release `body.json` pins, downloaded once from the plugin's repository and checked against
// its SHA-256 before anything uses it (from a copy of the plugin that brings its own, `file` in `body.json`, that one, checked
// the same), or a developer's local file (`PIXI_BODY_MACOS`, `PIXI_BODY_WINDOWS`,
// `PIXI_BODY_LINUX`). Never another version, never "latest".

import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { pluginFile } from "@earendil-works/chord/plugins";
import pins from "./body.json" with { type: "json" };
import { messages } from "./messages.ts";
import { SaidError } from "./said-error.ts";
import { type SystemName, sha256 } from "./systems.ts";

/** Where releases are downloaded from: `<base>/<version>/<asset>`. */
const RELEASES = "https://github.com/badlogic/pi-roam-pixi/releases/download";

/** How long a download may take. */
const DOWNLOAD_MS = 60_000;

/** The program for `system`: its hash, and its bytes once they are needed. Downloads are kept in `folder`. */
export async function bodyFile(
	system: SystemName,
	folder: string,
): Promise<{ readonly hash: string; readonly bytes: () => Promise<Uint8Array> }> {
	const local = process.env[`PIXI_BODY_${system.toUpperCase()}`];
	if (local) {
		const bytes = await readFile(local);
		return { hash: sha256(bytes), bytes: async () => bytes };
	}
	const pin: Pin | undefined = system === "linux" ? undefined : pins[system];
	if (pin === undefined || pin.sha256 === "")
		throw new SaidError(`no program is released for ${system} yet`, messages.message("notReleased"));
	return { hash: pin.sha256, bytes: () => (pin.file === undefined ? released(pin, folder) : brought(pin.file, pin)) };
}

/** A body as `body.json` names it: its release, its name there and its hash; `file`: where the plugin's own folder has it. */
type Pin = { readonly version: string; readonly asset: string; readonly sha256: string; readonly file?: string };

async function brought(file: string, pin: Pin): Promise<Uint8Array> {
	const bytes = await readFile(pluginFile(file));
	if (sha256(bytes) !== pin.sha256) throw new Error(`the program in ${file} is not the one body.json names`);
	return bytes;
}

async function released(pin: Pin, folder: string): Promise<Uint8Array> {
	const kept = join(folder, `${pin.asset}-${pin.sha256}`);
	const known = await readFile(kept).catch(() => undefined);
	if (known !== undefined && sha256(known) === pin.sha256) return known;
	const url = `${RELEASES}/${pin.version}/${pin.asset}`;
	const response = await fetch(url, { signal: AbortSignal.timeout(DOWNLOAD_MS) });
	if (!response.ok) throw new Error(`the program could not be downloaded: ${url} answered ${response.status}`);
	const bytes = new Uint8Array(await response.arrayBuffer());
	if (sha256(bytes) !== pin.sha256) throw new Error(`the program at ${url} is not the one this plugin was made for`);
	await mkdir(folder, { recursive: true });
	const part = `${kept}.${crypto.randomUUID()}`;
	await writeFile(part, bytes);
	await rename(part, kept);
	return bytes;
}
