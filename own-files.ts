// The files the plugin ships that its server and its workers read from its own folder.

import { readFile } from "node:fs/promises";
import { pluginFile } from "@earendil-works/chord/plugins";
import { Drawing } from "./drawing.ts";

let drawing: Promise<Drawing> | undefined;

/** His drawing, one for all callers here: put a look on and draw it without waiting in between. */
export function ownDrawing(): Promise<Drawing> {
	drawing ??= readFile(pluginFile("drawing.wasm")).then((bytes) => Drawing.load(bytes));
	return drawing;
}

/** How to write a look, as people read it too. */
export const lookGuide = (): Promise<string> => readFile(pluginFile("docs/looks.md"), "utf8");
