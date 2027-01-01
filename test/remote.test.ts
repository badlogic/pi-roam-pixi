// His body on another machine: over a connection to pi-env's daemon, as every SSH and Radius machine has one, here to this very
// computer. The system is found, the program put there and started, he puts on every look, and he is gone when it closes.
// On a Mac or Windows `PIXI_BODY_MACOS` or `PIXI_BODY_WINDOWS` names the program; elsewhere it is the one without a desktop.

import assert from "node:assert/strict";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { it } from "node:test";
import { fileURLToPath } from "node:url";
import { localDaemon } from "@earendil-works/pi-env";
import { BACKGROUND_CONTEXT as context } from "@earendil-works/pi-roam/v1";
import { Connection, RemoteExecutionEnv } from "@earendil-works/pi-roam/v1/server";
import type { MachineHost } from "@earendil-works/pi-roam/v1/server/environments";
import { Body } from "../body-process.ts";
import { finished, READY } from "../looks.ts";
import { findSystem, install, sha256 } from "../systems.ts";

it("is put on a remote machine, started, dressed and ended over its connection", async () => {
	process.env.PIXI_BODY_LINUX ??= fileURLToPath(new URL("../body/target/release/desktop-creature", import.meta.url));
	const folder = await mkdtemp(join(tmpdir(), "pixi-remote-"));
	const connection = new Connection({ command: [localDaemon()] });
	try {
		const info = await connection.info();
		const isWindows = info.os === "windows";
		// Only what putting a program there reads of a machine. Its home is a folder of the test's, so nothing is left behind.
		const host = {
			env: new RemoteExecutionEnv({ connection, id: "test:remote", cwd: isWindows ? homedir() : "/" }),
			home: folder,
			platform: isWindows ? "windows" : "posix",
			uploads: join(folder, "uploads"),
		} as unknown as MachineHost;
		const system = await findSystem(host, "There", context);
		const file = process.env[`PIXI_BODY_${system.name.toUpperCase()}`];
		assert.ok(file, `a program for ${system.name}`);
		const bytes = await readFile(file);
		const hash = sha256(bytes);
		const path = await install(host, system, hash, async () => bytes, context);
		assert.equal(sha256(await readFile(path)), hash);
		const again = await install(host, system, hash, () => assert.fail("put there twice"), context);
		assert.equal(again, path);
		const body = await Body.start(host, path, () => {});
		for (const look of READY.keys())
			assert.deepEqual(await body.ask({ do: "wear", look: finished({ look, changes: {} }), size: 1 }, context), {});
		const seen = await body.ask({ do: "look" }, context);
		assert.equal(typeof seen.hidden, "boolean");
		if (process.env.PIXI_STAYS !== undefined) await new Promise((r) => setTimeout(r, Number(process.env.PIXI_STAYS)));
		console.log(`${system.name}: here, hidden: ${seen.hidden}`);
		body.close();
		assert.equal(await body.ended, "he was hidden");
		const other = await Body.start(host, path, () => {});
		connection.close();
		assert.equal(await other.ended, "the connection to his computer was lost");
		await new Promise((resolve) => setTimeout(resolve, 1500));
	} finally {
		connection.close();
		await rm(folder, { recursive: true, force: true, maxRetries: 20 });
	}
});
