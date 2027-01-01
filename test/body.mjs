#!/usr/bin/env node
// The real program without a desktop (`body/src/system/still.rs`), and a socket beside it by which a test does what a person
// would: each line it gets there is a `HAND` frame's body, and the answer to `{ "state": true }` goes back.

import { spawn } from "node:child_process";
import { rmSync } from "node:fs";
import { createServer } from "node:net";

const body = spawn(process.env.PIXI_REAL_BODY, { stdio: ["pipe", "pipe", "inherit"] });
// Frames whole, as a hand's go in between.
let coming = Buffer.alloc(0);
process.stdin.on("data", (chunk) => {
	coming = Buffer.concat([coming, chunk]);
	while (coming.length >= 4 && coming.length >= coming.readUInt32LE(0) + 4) {
		const end = coming.readUInt32LE(0) + 4;
		body.stdin.write(coming.subarray(0, end));
		coming = coming.subarray(end);
	}
});
process.stdin.on("end", () => body.stdin.end());
body.on("close", (code) => process.exit(code ?? 1));

const STATE = 0xffff_fff0;
const asking = [];
let left = Buffer.alloc(0);
body.stdout.on("data", (chunk) => {
	left = Buffer.concat([left, chunk]);
	while (left.length >= 4 && left.length >= left.readUInt32LE(0) + 4) {
		const frame = left.subarray(0, left.readUInt32LE(0) + 4);
		left = left.subarray(frame.length);
		if (frame.readUInt32LE(5) === STATE) asking.shift()?.write(`${frame.toString("utf8", 9)}\n`);
		else process.stdout.write(frame);
	}
});

// One before this may have left it.
rmSync(process.env.PIXI_HANDS, { force: true });
createServer((socket) => {
	let text = "";
	socket.on("data", (chunk) => {
		text += chunk;
		for (let end = text.indexOf("\n"); end >= 0; end = text.indexOf("\n")) {
			const said = text.slice(0, end);
			// `{ "mic": n }`: so many bytes for his microphone.
			const mic = said.startsWith('{"mic"') ? JSON.parse(said).mic : undefined;
			const line = mic === undefined ? Buffer.from(said) : Buffer.alloc(mic);
			text = text.slice(end + 1);
			const head = Buffer.alloc(9);
			head.writeUInt32LE(line.length + 5, 0);
			head[4] = mic === undefined ? 9 : 7;
			head.writeUInt32LE(STATE, 5);
			if (line.includes('"state"')) asking.push(socket);
			body.stdin.write(Buffer.concat([head, line]));
		}
	});
	socket.on("error", () => {});
}).listen(process.env.PIXI_HANDS);
