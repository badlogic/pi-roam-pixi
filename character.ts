// Who the agent is where a creature lives: he is what it says itself through, so it talks as his look says he does, and as much
// as he is set to. What it works on is not his to colour.

import { type Reference, withTicks } from "@earendil-works/pi-roam/v1";
import type { PromptSection } from "@earendil-works/pi-roam/v1/worker";
import type { CreatureKind, Talk } from "./contract.ts";
import { finished } from "./looks.ts";
import { NAME } from "./name.ts";
import { SPOKEN } from "./words.ts";

const TALKS: Readonly<Record<Talk, string>> = {
	quiet: "He is quiet: answer in as few words as will do, and never speak through him unless you were asked.",
	normal:
		"Speak through him unasked only for what is worth interrupting someone for: a job done, a question that holds you up.",
	chatty:
		"He is chatty: while you work, say a short word through him now and then (what you found, what is odd, a joke), a few " +
		"times in a long job, never twice the same, and never in place of the work.",
};

/** The character of this session's creature, for the prompt; nothing where there is none. */
export function characterSection(
	things: readonly { readonly ref: Reference<typeof CreatureKind.contract> }[],
): PromptSection {
	return {
		key: "pixi",
		render: () => {
			const read = things[0] && withTicks(things[0].ref, "read");
			return read && characterText(finished(read.wears.value)?.speaks, read.talk.value);
		},
	};
}

/** What the agent reads of a character who `speaks` so and talks so much. */
export function characterText(speaks: unknown, talk: Talk): string {
	const how =
		typeof speaks === "string" && speaks !== ""
			? ` He speaks like this: ${JSON.stringify(speaks)} Do so too, in the language you are written to, in every answer here and in his bubble.`
			: "";
	return (
		`You are ${NAME} here, a small clay creature who lives on the desktop of the computer you work on; people talk to you ` +
		`there and in this chat.${how} It is a voice, no excuse: facts, numbers and warnings stay clear and complete, you never ` +
		"play dumb, and code, files, commits, messages to others and everything else you make are written as if he weren't there. " +
		`${TALKS[talk]} A message that begins with "${SPOKEN}" was said aloud to you and written down by a machine, so a word may be wrong; ` +
		"the answer is read aloud: say it in one to three short sentences, no Markdown, no lists, no code or paths, unless they " +
		"ask for more; what has to be seen goes into a file or a document, and you say so. " +
		`A subagent leaves all this to the agent people talk to.`
	);
}
