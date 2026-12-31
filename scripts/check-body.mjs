// Checks a built body on the system it is for: what it needs and runs on, and that it starts, says its version, puts on every
// ready look, answers whether or not somebody is signed in at a screen there, and ends with its input.
//
//   node scripts/check-body.mjs [the version it has to be, a release's tag]

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Decoder, encode, KIND, PROTOCOL } from "../protocol.ts";
import { finished, READY } from "../looks.ts";

const isMac = process.platform === "darwin";
const file = fileURLToPath(new URL(`../body/bin/${isMac ? "pixi-macos" : "pixi-windows.exe"}`, import.meta.url));
const wanted = process.argv[2];

if (isMac) {
	const processors = execFileSync("lipo", ["-archs", file], { encoding: "utf8" }).trim().split(" ").sort();
	assert.deepEqual(processors, ["arm64", "x86_64"]);
	for (const processor of processors) {
		const build = execFileSync("vtool", ["-arch", processor, "-show-build", file], { encoding: "utf8" });
		assert.equal(build.match(/minos ([\d.]+)/)?.[1], "14.0");
	}
	execFileSync("codesign", ["--verify", "--strict", file]);
} else {
	const text = readFileSync(file, "latin1");
	for (const [name] of text.matchAll(/\b(?:vcruntime|msvcp|ucrtbased|libunwind|libgcc)[\w-]*\.dll/gi))
		assert.fail(`it needs ${name}, which Windows does not bring`);
}

const body = spawn(file, { stdio: ["pipe", "pipe", "inherit"] });
const timer = setTimeout(() => {
	console.error("he did not answer within 60 s");
	body.kill();
	process.exit(1);
}, 60_000);
const heard = [];
let wake = () => {};
const decoder = new Decoder((frame) => {
	heard.push(frame);
	wake();
});
body.stdout.on("data", (bytes) => decoder.push(bytes));
const next = async () => {
	while (heard.length === 0)
		await new Promise((resolve) => {
			wake = resolve;
		});
	return heard.shift();
};
let last = 0;
const ask = async (request) => {
	body.stdin.write(encode(KIND.request, ++last, request));
	const { kind, id, body: answer } = await next();
	assert.deepEqual([kind, id], [KIND.answer, last], JSON.stringify(answer));
	return answer;
};

const hello = await next();
assert.equal(hello.kind, KIND.hello);
assert.equal(hello.body.protocol, PROTOCOL);
assert.equal(hello.body.system, isMac ? "macos" : "windows");
const source = readFileSync(new URL("../body/src/wire.rs", import.meta.url), "utf8");
assert.equal(hello.body.version, source.match(/BODY: &str = "([^"]+)"/)?.[1]);
if (wanted !== undefined) assert.equal(hello.body.version, wanted);

for (const look of READY.keys())
	assert.deepEqual(await ask({ do: "wear", look: finished({ look, changes: {} }), size: 1 }), {});
assert.equal(typeof (await ask({ do: "look" })).hidden, "boolean");

body.stdin.end();
await new Promise((resolve) => body.once("close", resolve));
clearTimeout(timer);
console.log(`ok: ${hello.body.version}, ${READY.size} looks`);
