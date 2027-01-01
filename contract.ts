// The plugin's kinds. The creature (`badlogic.pixi.creature`): a thing in a session, seen on the desktop of the machine that
// session works on, through whom people there talk to its agent. And the tools (`badlogic.pixi.tools`): whether agents may
// speak and act through him, one switch each. Data only: every facet imports it.

import {
	arr,
	bool,
	editor,
	type IdOf,
	int,
	method,
	nul,
	num,
	obj,
	oneOf,
	opt,
	type Static,
	str,
	viewer,
} from "@earendil-works/pi-roam/v1";
import { toolSwitches } from "@earendil-works/pi-roam/v1/harness";
import { LookChange, SavedLook, Wears } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { Personality } from "./personality.ts";
import { pixiPlugin } from "./plugin.ts";

/**
 * Where he is: `away` (switched off), `coming`, `here` (on `machine`'s desktop), or `stuck` (`why`: what is in the way; he
 * tries again by himself, or once the session works somewhere else).
 */
export const Whereabouts = obj({ kind: oneOf("away", "coming", "here", "stuck"), machine: str(), why: str() });

/** Where he is (see `Whereabouts`). */
export type Whereabouts = Static<typeof Whereabouts>;

/** How much he says by himself: only what he is asked, what is worth it, or also a remark now and then. */
export const Talk = oneOf("quiet", "normal", "chatty");

/** How much he says by himself (see `Talk`). */
export type Talk = Static<typeof Talk>;

/** How he is set up: how large he is, 1 as drawn, and how much he says. */
export const SETUP = { size: num({ min: 0.6, max: 2 }), talk: Talk };

/** What a look may be called. */
export const LookName = str({ min: 1, max: 40 });

/** The creature: whether he is out, where he is, and how he looks. Made in a session only. */
const CreatureKindV1 = pixiPlugin.thing("creature", {
	version: 1,
	make: { atLeast: editor },
	state: {
		out: bool(),
		where: Whereabouts,
		wears: Wears,
		/** The looks saved by whose Pixi it is, and how many he had on before this one. */
		saved: arr(SavedLook),
		before: int(),
		...SETUP,
	},
	methods: {
		/** Lets him out onto the desktop, or takes him in. */
		setOut: method(obj({ out: bool() }), nul()),
		/** Sets him up; what is left out stays. */
		setUp: method(obj({ size: opt(SETUP.size), talk: opt(Talk) }), nul()),
		/** Changes his look; refused with what is wrong when he can't wear it. */
		change: method(LookChange, nul()),
		/** Puts the look before on him again; refused when there is none. */
		back: method(obj({}), nul()),
		/** Keeps the look he has on under a name, over one saved there before; `forget` drops one. */
		save: method(obj({ name: LookName }), nul()),
		forget: method(obj({ name: LookName }), nul()),
	},
	ticks: {
		read: {
			label: messages.message("tickRead"),
			gives: ["out", "where", "wears", "saved", "before", "size", "talk"],
			atLeast: viewer,
		},
		edit: {
			label: messages.message("tickEdit"),
			gives: ["read", "setOut", "setUp", "change", "back", "save", "forget"],
			atLeast: editor,
		},
	},
	/** The look he comes with. */
	input: LookChange,
});

/** Whether he can speak: he does; speech is on its way, nobody set it up yet, or there is no Voice mode plugin. */
export const VoiceState = oneOf("ready", "going", "unset", "missing");

/** Whether he can speak (see `VoiceState`). */
export type VoiceState = Static<typeof VoiceState>;

/** What version 3 showed of a talk. */
const Conversing = obj({
	on: bool(),
	mic: bool(),
	voice: bool(),
	phase: oneOf("off", "starting", "listening", "hearing", "thinking", "speaking"),
});

/** The letter of the key that mutes the microphone during one. */
export const KeyLetter = str({ pattern: "^[A-Z]$" });

/** The creature with a voice: whether he says aloud what stands in his bubble. */
const CreatureKindV2 = CreatureKindV1.evolve((e) =>
	e
		.addState("speaks", bool())
		.addMethod("setSpeaks", obj({ speaks: bool() }), nul())
		.addMethod("voiceState", obj({}), obj({ state: VoiceState }))
		.changeTick("read", {
			gives: ["out", "where", "wears", "saved", "before", "size", "talk", "speaks", "voiceState"],
		})
		.changeTick("edit", {
			gives: ["read", "setOut", "setUp", "change", "back", "save", "forget", "setSpeaks"],
		}),
);

/** The creature one can talk with; what was on showed in his tab. */
const CreatureKindV3 = CreatureKindV2.evolve((e) =>
	e
		.addState("conversing", Conversing)
		.addState("key", KeyLetter)
		.addMethod("converse", obj({ on: bool(), mic: bool(), voice: bool() }), nul())
		.addMethod("setKey", obj({ key: KeyLetter }), nul())
		.changeTick("read", {
			gives: [
				"out",
				"where",
				"wears",
				"saved",
				"before",
				"size",
				"talk",
				"speaks",
				"voiceState",
				"conversing",
				"key",
			],
		})
		.changeTick("edit", {
			gives: ["read", "setOut", "setUp", "change", "back", "save", "forget", "setSpeaks", "converse", "setKey"],
		}),
);

/** The creature one talks with at his bubble alone. */
const CreatureKindV4 = CreatureKindV3.evolve((e) =>
	e
		.changeTick("read", {
			gives: ["out", "where", "wears", "saved", "before", "size", "talk", "speaks", "voiceState", "key"],
		})
		.changeTick("edit", {
			gives: ["read", "setOut", "setUp", "change", "back", "save", "forget", "setSpeaks", "setKey"],
		})
		.removeState("conversing")
		.removeMethod("converse"),
);

/** The programs he doesn't read when he is set down on their windows. */
export const Unread = arr(str({ min: 1, max: 80 }), { max: 100 });

/** The creature who looks at the window he is set down on. */
const CreatureKindV5 = CreatureKindV4.evolve((e) =>
	e
		.addState("looks", bool())
		.addState("unread", Unread)
		.addMethod("setLooks", obj({ looks: opt(bool()), unread: opt(Unread) }), nul())
		.changeTick("read", {
			gives: [
				"out",
				"where",
				"wears",
				"saved",
				"before",
				"size",
				"talk",
				"speaks",
				"voiceState",
				"key",
				"looks",
				"unread",
			],
		})
		.changeTick("edit", {
			gives: ["read", "setOut", "setUp", "change", "back", "save", "forget", "setSpeaks", "setKey", "setLooks"],
		}),
);

/** What a change of his personality answers: whether it was made, and the text that counts now. */
export const PersonalityChange = obj({ isChanged: bool(), text: Personality });

/** The creature with a personality of his own, apart from his look. */
const CreatureKindV6 = CreatureKindV5.evolve((e) =>
	e
		/** The text that counts now, whether it is the one he came with, and how many there are to go back to. */
		.addState("personality", obj({ text: Personality, isDefault: bool(), before: int() }))
		/**
		 * Writes it whole; without `text` the one he came with again. `from`: the text it was written from; where another counts by now
		 * nothing is changed.
		 */
		.addMethod("setPersonality", obj({ text: opt(Personality), from: opt(Personality) }), PersonalityChange)
		/** The text before again; refused where there is none. */
		.addMethod("backPersonality", obj({}), PersonalityChange)
		.changeTick("read", {
			gives: [
				"out",
				"where",
				"wears",
				"saved",
				"before",
				"size",
				"talk",
				"speaks",
				"voiceState",
				"key",
				"looks",
				"unread",
				"personality",
			],
		})
		.changeTick("edit", {
			gives: [
				"read",
				"setOut",
				"setUp",
				"change",
				"back",
				"save",
				"forget",
				"setSpeaks",
				"setKey",
				"setLooks",
				"setPersonality",
				"backPersonality",
			],
		}),
);

/** The folder a session works in on a computer. */
export const FolderOn = obj({ machine: str(), folder: str() });

/** The folder a session works in on a computer (see `FolderOn`). */
export type FolderOn = Static<typeof FolderOn>;

/** The creature who knows his session's way back: where it worked on each computer. */
export const CreatureKind = CreatureKindV6.evolve((e) =>
	e
		/** The folder his session had last on each computer it was on, the latest last. */
		.addState("folders", arr(FolderOn))
		.changeTick("read", {
			gives: [
				"out",
				"where",
				"wears",
				"saved",
				"before",
				"size",
				"talk",
				"speaks",
				"voiceState",
				"key",
				"looks",
				"unread",
				"personality",
				"folders",
			],
		}),
);

/** A creature's id. */
export type CreatureId = IdOf<typeof CreatureKind>;
export const CreatureId = str<CreatureId>();

/** His one view. */
export const CreatureView = pixiPlugin.view("creature");

/** Every creature of the Pi: whom the server keeps on the desktops. */
export const Creatures = pixiPlugin.selection("creatures", {
	kinds: [CreatureKind],
	depth: "everything",
	sort: [{ by: "name", dir: "asc" }],
});

/** The tools' switches, in the order Settings shows them. */
export const PIXI_SWITCHES = [
	"come",
	"leave",
	"see",
	"say",
	"ask",
	"go",
	"mood",
	"look-read",
	"look-change",
	"look-picture",
	"look-save",
	"look-back",
	"look-forget",
	"set-up",
	"personality-read",
	"personality-write",
	"new-session",
] as const;

/** The tools: one switch per tool; Use gives the agents those switched on. */
export const PixiToolsKind = pixiPlugin.thing("tools", toolSwitches(PIXI_SWITCHES, `${NAME}'s tools`));
