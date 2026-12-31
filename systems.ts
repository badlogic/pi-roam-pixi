// The systems he has a body for, and everything that depends on the system: how a machine's is found, where the program
// goes, how it is checked and started. This way of putting a program on a machine is the computer use plugin's
// (`systems.ts` there, MIT, the same author), cut down to what he needs.

import { createHash } from "node:crypto";
import type { Context } from "@earendil-works/pi-roam/v1";
import type { ExecutionEnv } from "@earendil-works/pi-roam/v1/server";
import type { MachineHost } from "@earendil-works/pi-roam/v1/server/environments";
import { messages } from "./messages.ts";
import { SaidError } from "./said-error.ts";

/** The systems with a body. `linux` is the stand-in without a desktop, for tests: only a developer's local file. */
export type SystemName = "macos" | "windows" | "linux";

/** What the plugin does its own way on a system. */
export type System = {
	readonly name: SystemName;
	/** The program's full path on `host`, in a folder named by its hash. */
	path(host: MachineHost, hash: string): string;
	/** The program's hash at `path`, `""` where there is none. */
	hash(env: ExecutionEnv, path: string, context: Context): Promise<string>;
	/** Makes the file executable. */
	allow(env: ExecutionEnv, path: string, context: Context): Promise<void>;
};

/** `sum`: the command that prints a file's SHA-256 first. */
const posix = (name: SystemName, folder: string, sum: readonly string[]): System => ({
	name,
	path: (host, hash) => `${host.home}/${folder}/badlogic.pixi/${hash}/pixi`,
	hash: async (env, path, context) => (await run(env, [...sum, path], context)).out.split(" ", 1)[0]!,
	allow: async (env, path, context) => {
		const { code, out } = await run(env, ["/bin/chmod", "755", path], context);
		if (code !== 0) throw new Error(`the program can't be made to run: ${out}`);
	},
});

const macos = posix("macos", "Library/Caches", ["/usr/bin/shasum", "-a", "256"]);
const linux = posix("linux", ".cache", ["sha256sum"]);

const windows: System = {
	name: "windows",
	// Beside the uploads folder: Pi's own folder in `%LOCALAPPDATA%`, wherever that is.
	path: (host, hash) => `${host.uploads.replace(/[\\/][^\\/]+$/, "")}\\badlogic.pixi\\${hash}\\pixi.exe`,
	hash: async (env, path, context) => {
		const { out } = await run(env, ["certutil.exe", "-hashfile", path, "SHA256"], context);
		// Its line alone: the path it names holds the hash as well.
		return (
			out
				.split(/\r?\n/)
				.find((line) => /^[0-9a-f]{64}$/i.test(line.trim()))
				?.trim()
				.toLowerCase() ?? ""
		);
	},
	allow: async () => {},
};

/** The lowest macOS his body is built for (`scripts/build-body.sh`). */
const MINIMUM_MACOS = 14;

/** The system of the machine behind `host`, named `name` where it has none he lives on. */
export async function findSystem(host: MachineHost, name: string, context: Context): Promise<System> {
	if (host.platform === "windows") return windows;
	const { out } = await run(host.env, ["uname", "-s"], context);
	if (out === "Darwin") {
		const { out: version } = await run(host.env, ["/usr/bin/sw_vers", "-productVersion"], context);
		if (Number.parseInt(version, 10) < MINIMUM_MACOS)
			throw new SaidError(
				`${name} runs macOS ${version}: he needs ${MINIMUM_MACOS} or newer`,
				messages.message("tooOld", name, version, MINIMUM_MACOS),
			);
		return macos;
	}
	if (out === "Linux" && process.env.PIXI_BODY_LINUX) return linux;
	throw new SaidError(`${name} is neither a Mac nor a Windows PC`, messages.message("noDesktop", name));
}

/** Puts the program `bytes` with `hash` where `system` keeps it on `host`, unless it is there; answers its path. */
export async function install(
	host: MachineHost,
	system: System,
	hash: string,
	bytes: () => Promise<Uint8Array>,
	context: Context,
): Promise<string> {
	const { env } = host;
	const path = system.path(host, hash);
	if ((await system.hash(env, path, context)) === hash) return path;
	const program = await bytes();
	if (sha256(program) !== hash) throw new Error("the program changed while it was copied: try again");
	const made = await env.createDir(path.replace(/[\\/][^\\/]+$/, ""), { recursive: true }, context);
	if (!made.ok) throw made.error;
	// A name of its own: another Pi may put the same program there at the same time, and the last move wins.
	const part = `${path}.${crypto.randomUUID()}`;
	try {
		const written = await env.writeFile(part, program, context);
		if (!written.ok) throw written.error;
		if ((await system.hash(env, part, context)) !== hash) throw new Error("the program's copy is damaged: try again");
		await system.allow(env, part, context);
		const moved = await env.renameFile(part, path, context);
		// One that runs keeps its file on Windows; another Pi put this very one there.
		if (!moved.ok && (await system.hash(env, path, context)) !== hash) throw moved.error;
	} finally {
		await env.remove(part, { force: true }, context);
	}
	return path;
}

/** The bytes' SHA-256 in hex. */
export function sha256(bytes: Uint8Array): string {
	return createHash("sha256").update(bytes).digest("hex");
}

/** How long a command on the machine may take. */
const COMMAND_SECONDS = 30;

/** Runs `command` on a machine: its exit code and what it wrote. Throws when it could not run. */
async function run(env: ExecutionEnv, command: readonly string[], context: Context) {
	let out = "";
	const onOutput = (text: string) => {
		out += text;
	};
	const result = await env.exec(command, { timeout: COMMAND_SECONDS, onOutput }, context);
	if (!result.ok) throw result.error;
	return { code: result.value.exitCode, out: out.trim() };
}
