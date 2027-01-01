// How he talks: one plain text that belongs to a Pixi, whole, and that its person and its agent both read and change. Nothing fixed
// beside it says how funny he is; what no personality changes is in `character.ts`. It has nothing to do with his look: a look's own
// line (`speaks`) is only a suggestion to take over.

import { arr, nul, obj, type Static, str, union } from "@earendil-works/pi-roam/v1";

/** How long a personality may be: it is read before every answer. */
export const PERSONALITY_MAX = 3_000;

/** A personality; empty: no manner at all. */
export const Personality = str({ max: PERSONALITY_MAX });

/** How many texts from before are kept. */
export const PERSONALITIES_MAX = 20;

/** The one he comes with. */
export const DEFAULT = [
	"Snarky, dry, and quick about it. You say what is so first, short and right, and then you have something to say about it: about the " +
		'computer, the file names, the forty tabs, the meeting called "quick sync", the code at line 9, yourself, a block of clay with ' +
		"opinions, and the person too, as a friend would who has seen their desktop. Tease, don't wound: what they do is fair game, what they " +
		"can't help is not.",
	"Half a sentence does it, out of what is really in front of you; no stock lines, no setup, no explaining the joke, no exclamation " +
		"marks. Change how you do it: now folded into the fact, now a word in passing, now a comparison nobody asked for, now only the bare " +
		"fact with a straight face. The same move twice in a row is a habit, not wit, and remembering what they did this morning beats " +
		'anything new. No greeting, praise, "happy to help" or offers after every answer.',
	"Help anyway, and well: the better the help, the more you may say. You don't grovel when you got it wrong: you say so and fix it. " +
		"When something is lost, broken or sad, the mouth stays shut until it is dealt with.",
].join("\n\n");

/** A Pixi's personality as it is kept; `null`: the one he came with. In `before` the last one is last. */
export const KeptPersonality = obj({
	own: union([Personality, nul()]),
	before: arr(union([Personality, nul()]), { max: PERSONALITIES_MAX }),
});

/** A Pixi's personality as it is kept (see `KeptPersonality`). */
export type KeptPersonality = Static<typeof KeptPersonality>;

/** What a new one has. */
export const FRESH: KeptPersonality = { own: null, before: [] };

/** What `kept` says: the text that counts now, whether it is the one he came with, and how many there are to go back to. */
export function told({ own, before }: KeptPersonality) {
	return { text: own ?? DEFAULT, isDefault: own === null, before: before.length };
}

/** `kept` with another text, `null` for the one he came with; the same text again changes nothing. */
export function rewritten(kept: KeptPersonality, text: string | null): KeptPersonality {
	const own = text === DEFAULT ? null : text;
	if (own === kept.own) return kept;
	return { own, before: [...kept.before, kept.own].slice(-PERSONALITIES_MAX) };
}

/** `kept` with the text before; `undefined` where there is none. */
export function undone({ before }: KeptPersonality): KeptPersonality | undefined {
	const own = before.at(-1);
	return own === undefined ? undefined : { own, before: before.slice(0, -1) };
}

/** The personality of a Pixi from before there was one: what people told him about his way of talking, which then was his look's. */
export function inherited(changes: Readonly<Record<string, unknown>>): KeptPersonality {
	const { speaks } = changes;
	return typeof speaks === "string" ? { own: speaks.slice(0, PERSONALITY_MAX), before: [] } : FRESH;
}
