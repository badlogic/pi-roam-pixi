// Where the time goes between somebody's last word and his first sound, one line in the server's log for each exchange: when what was
// said was understood, arrived in the session, when the agent began, what it did before its first sentence, when that was asked of the
// speech service and heard. Times and names only, never what was said.

import type { AssistantMessage, ConversationView } from "@earendil-works/pi-roam/v1/web";

/** The steps of an exchange, in their order. */
type Step = "understood" | "arrived" | "run" | "thinks" | "writes" | "sentence" | "sound";

/** One exchange, from the last word on. */
export class Record {
	readonly #name: string;
	readonly #since: number;
	readonly #before: number;
	readonly #steps = new Map<string, number>();
	#isTold = false;

	/** `silence`: how many seconds ago the last word was; `before`: the last entry there is before it. */
	constructor(name: string, silence: number, before: number) {
		this.#name = name;
		this.#since = Date.now() - silence * 1000;
		this.#before = before;
		this.mark("understood");
	}

	/** Whether he isn't heard yet, and nothing says why. */
	get isOpen(): boolean {
		return !this.#isTold;
	}

	mark(step: Step | `tool ${string}`): void {
		if (!this.#isTold && !this.#steps.has(step)) this.#steps.set(step, Date.now() - this.#since);
	}

	/** What the agent does now. */
	look(view: ConversationView): void {
		if (this.#isTold) return;
		const live = view.docs["pi.live"] as
			| { readonly run?: unknown; readonly generation?: { readonly message?: AssistantMessage } }
			| undefined;
		if (live?.run) this.mark("run");
		for (const message of [...this.#messages(view), live?.generation?.message]) {
			for (const [at, part] of (message?.content ?? []).entries()) {
				if (part.type === "thinking") this.mark("thinks");
				else if (part.type === "text") this.mark("writes");
				else if (part.type === "toolCall") this.mark(`tool ${part.name} ${message!.timestamp}.${at}`);
			}
		}
	}

	/** Writes it down, once: he is heard, or why he isn't. */
	tell(how: string, view: ConversationView | undefined): void {
		if (this.#isTold) return;
		this.#isTold = true;
		const steps = [...this.#steps].map(
			([step, ms]) => `${step.replace(/^(tool \S+) .*/, "$1")} ${(ms / 1000).toFixed(1)}`,
		);
		const first = view && this.#messages(view)[0];
		const usage = first?.usage;
		const read = usage === undefined ? 0 : usage.input + usage.cacheRead + usage.cacheWrite;
		const about =
			first === undefined ? "" : ` | ${first.model}, read ${read} tokens, ${usage?.cacheRead ?? 0} of them cached`;
		console.log(`[pixi talk ${this.#name}] last word, ${steps.join(", ")} s: ${how}${about}`);
	}

	#messages(view: ConversationView): AssistantMessage[] {
		return view.entries.flatMap(({ id, model }) => {
			const message = model?.[0];
			return id > this.#before && message?.role === "assistant" ? [message] : [];
		});
	}
}
