// A failure that both read: agents and logs its English text, a person its message in their own language.

import type { MessageData } from "@earendil-works/pi-roam/v1";

/** A failure with words for a person. */
export class SaidError extends Error {
	readonly said: MessageData;

	constructor(text: string, said: MessageData) {
		super(text);
		this.said = said;
	}
}
