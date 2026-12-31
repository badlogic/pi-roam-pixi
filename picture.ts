// A picture of him for an agent: one or more poses side by side as a PNG, cut to what there is to see.

import { crc32, deflateSync } from "node:zlib";
import type { Drawing, Pose } from "./drawing.ts";

/** Pixels each way of one pose before it is cut. */
const SIDE = 520;
/** Around him, and what is behind him: light, as his shadow needs something to fall on. */
const MARGIN = 12;
const BACK = [243, 239, 230] as const;
/** Into a pose, where its movement shows. */
const MOMENT = 0.45;

/** Him in `poses`, from left to right, in the look `drawing` has on. */
export function pictureOf(drawing: Drawing, poses: readonly Pose[]): Uint8Array {
	const drawn = poses.map((pose) => drawing.draw({ pose, t: MOMENT }, SIDE).slice());
	let [left, top, right, bottom] = [SIDE, SIDE, 0, 0];
	for (const pixels of drawn)
		for (let i = 3; i < pixels.length; i += 4)
			if (pixels[i]! > 0) {
				const at = (i - 3) / 4;
				const [x, y] = [at % SIDE, Math.floor(at / SIDE)];
				[left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x), Math.max(bottom, y)];
			}
	[left, top] = [Math.max(left - MARGIN, 0), Math.max(top - MARGIN, 0)];
	[right, bottom] = [Math.min(right + MARGIN, SIDE - 1), Math.min(bottom + MARGIN, SIDE - 1)];
	const [wide, high] = [right - left + 1, bottom - top + 1];
	const rows = new Uint8Array(high * (1 + wide * drawn.length * 3));
	let to = 0;
	for (let y = top; y <= bottom; y++) {
		to++; // the row's filter: none
		for (const pixels of drawn)
			for (let x = left; x <= right; x++) {
				const from = (y * SIDE + x) * 4;
				const part = pixels[from + 3]! / 255;
				for (let c = 0; c < 3; c++) rows[to++] = pixels[from + c]! * part + BACK[c]! * (1 - part);
			}
	}
	return png(wide * drawn.length, high, rows);
}

/** Rows of red, green and blue, each behind its filter byte, as a PNG. */
function png(width: number, height: number, rows: Uint8Array): Uint8Array {
	const head = Buffer.alloc(13);
	head.writeUInt32BE(width, 0);
	head.writeUInt32BE(height, 4);
	head.set([8, 2, 0, 0, 0], 8);
	const chunk = (kind: string, data: Uint8Array) => {
		const body = Buffer.concat([Buffer.from(kind, "latin1"), data]);
		const out = Buffer.alloc(body.length + 8);
		out.writeUInt32BE(data.length, 0);
		out.set(body, 4);
		out.writeUInt32BE(crc32(body), body.length + 4);
		return out;
	};
	const start = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
	return Buffer.concat([start, chunk("IHDR", head), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}
