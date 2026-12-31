// His drawing on a page: fetched once, when he is first shown there.

import { Drawing } from "./drawing.ts";
import wasm from "./drawing.wasm?url";

let bytes: Promise<ArrayBuffer> | undefined;

/** A drawing of its own, for one look at a time. */
export async function pageDrawing(): Promise<Drawing> {
	bytes ??= fetch(wasm).then((response) => {
		if (!response.ok) throw new Error(`his drawing answered ${response.status}`);
		return response.arrayBuffer();
	});
	// A failed load is tried again by the next one shown.
	bytes.catch(() => {
		bytes = undefined;
	});
	return Drawing.load(await bytes);
}
