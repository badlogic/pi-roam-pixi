// The agents' tools (`badlogic__pixi__tools__<verb>`), behind code mode: each acts on the creature of the calling session.

import {
	agentTool,
	arr,
	bool,
	type Ctx,
	described,
	forbidden,
	int,
	invalid,
	lit,
	nul,
	num,
	obj,
	oneOf,
	opt,
	type PiRoamPrincipal,
	SessionId,
	sessionOf,
	str,
	union,
	until,
	Workspace,
	WorkspaceId,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { MachineId, Machines } from "@earendil-works/pi-roam/v1/environments";
import { SessionWorkspace } from "@earendil-works/pi-roam/v1/sessions";
import { chord } from "@earendil-works/pi-roam/v1/worker";
import {
	answered,
	type CodeModeTool,
	defineTool,
	getThingWith,
	MAKER_NOTE,
	makeAsAgents,
	makeWorkspaceAsAgents,
	WORKSPACE_FROM,
} from "@earendil-works/pi-roam/v1/worker/harness";
import { CreatureKind, LookName, type PIXI_SWITCHES, PixiToolsKind, SETUP, Unread, VoiceState } from "./contract.ts";
import { mayWork, placeOn, whereTo } from "./desktop-choice.ts";
import { POSES, type Pose } from "./drawing.ts";
import { changed, FIRST, finished, Json, LOOK_CHANGE, READY, Wears } from "./looks.ts";
import { NAME } from "./name.ts";
import { AgentsCreature, Desktops } from "./own.ts";
import { lookGuide, ownDrawing } from "./own-files.ts";
import { PERSONALITY_MAX, Personality } from "./personality.ts";
import { pictureOf } from "./picture.ts";
import { madeTogether } from "./pixi-session.ts";
import { type Command, DeskWindow, Mood, TEXT_MAX } from "./protocol.ts";

/** A picture as a tool answers it, and the poses one may show. */
const Pictured = obj({ image: obj({ type: lit("image"), data: str(), mimeType: str() }) });
/** A computer to choose from, as `new_session` answers it. */
const Desktop = obj({
	machine: MachineId,
	name: str(),
	system: oneOf("macos", "windows", "linux"),
	isOffline: bool(),
});
const CALM: readonly Pose[] = ["calm"];
const Poses = arr(oneOf(...POSES), { min: 1, max: 6 });

/** The namespace's one line in every request. */
export const PIXI_DESCRIPTION = `${NAME}, a small creature on the desktop of the Mac or Windows PC you work on: speak, ask and point at windows through him; people there click him to talk to you.`;

/** How to use the tools, on demand. */
export const PIXI_INSTRUCTIONS =
	`People at the computer write to you through ${NAME}, set him down on a window or throw him; it reaches you as a ` +
	"message, and your final answer to it shows in his bubble by itself. Use say for a word in between or unasked, not while you are talked with. " +
	"ask answers at once: what they choose comes later as a message. He only shows and tells; to work inside an app use " +
	"the computer use tools, if you have them. His look is data: look_read with `guide: true` says how to write one, " +
	"look_change changes it, on the desktop at once, and answers a picture: look at it before you say it is done. Asked " +
	"to talk another way (meaner, a pirate, no jokes), read his personality, write it anew as a whole with that in it, and say in a line " +
	"what you changed; you follow it from your next answer on. People change all of him by asking you: his eyes, hands, extras and colours " +
	"are his look, and set_up has his size, how much he says, speaking aloud and which windows he reads. Asked " +
	"for something that isn't a ready look (a dog, a pirate), start from the nearest one, change it in a few steps, and " +
	"save it once the person likes it. new_session makes a session with a " +
	`${NAME} of its own.`;

/** `names` with `more` and without `less`; large and small letters are the same. */
function listed(names: readonly string[], more: readonly string[], less: readonly string[]): string[] {
	const isIn = (all: readonly string[], name: string) => all.some((one) => one.toLowerCase() === name.toLowerCase());
	const all = names.filter((name) => !isIn(less, name));
	for (const name of more) if (!isIn(all, name)) all.push(name);
	return all;
}

const toolName = (verb: (typeof PIXI_SWITCHES)[number]) => agentTool(PixiToolsKind.name, verb);

/** The tools of session `session`. */
export function pixiTools(session: SessionId): CodeModeTool[] {
	const run = async (command: Command, context: Parameters<typeof chord>[1]) => {
		const { answer } = await chord(
			async (ctx) => (await ctx.get(AgentsCreature, { session })).run({ command }, ctx),
			context,
		);
		return JSON.parse(answer) as never;
	};
	/** Shows or hides him; without one in the session yet, showing makes him. */
	const setOut = (out: boolean, context: Parameters<typeof chord>[1]) =>
		chord(async (ctx) => {
			const creature = await (await ctx.get(AgentsCreature, { session })).creature({}, ctx);
			if (creature !== null) await (await getThingWith(CreatureKind, creature, "edit", ctx)).setOut({ out }, ctx);
			else if (out) {
				// As the session's agents: they need an Editor's role in their session, as for any thing.
				const place = withTicks(await ctx.get(Workspace, { workspace: session as unknown as WorkspaceId }), "make");
				if (place === undefined) throw forbidden(`${NAME}: this session's agents may not make things here`);
				await place.makeThing({ kind: CreatureKind.name, name: NAME, input: {} }, ctx);
			}
		}, context);
	/** The creature here, for an agent that may do `tick` with him. */
	const creature = async <T extends "read" | "edit">(tick: T, ctx: Ctx<PiRoamPrincipal>) => {
		const thing = await (await ctx.get(AgentsCreature, { session })).creature({}, ctx);
		if (thing === null) throw invalid("args", `there is no ${NAME} in this session yet: show him with come`);
		return getThingWith(CreatureKind, thing, tick, ctx);
	};
	/** What he wears now. */
	const worn = async (ctx: Ctx<PiRoamPrincipal>) => (await creature("read", ctx)).wears.value;
	/** Him in `wears`, for the agent to see. */
	const pictured = async (wears: Wears, poses: readonly Pose[]) => {
		const drawing = await ownDrawing();
		// Checked on the server before he got it: the same drawing takes it here.
		const wrong = drawing.wear(finished(wears)!);
		if (wrong !== undefined) throw invalid("args", wrong);
		const data = Buffer.from(pictureOf(drawing, poses)).toString("base64");
		const image = { type: "image" as const, data, mimeType: "image/png" as const };
		return { output: [image, { type: "text" as const, text: poses.join(", ") }], structuredOutput: { image } };
	};
	return [
		defineTool({
			name: toolName("come"),
			description: `Shows ${NAME} on the desktop of the machine this session works on, when a person asks for him. He takes a few seconds; see says whether he is there. Answers null.`,
			parameters: obj({}),
			structuredOutputSchema: nul(),
			execute: async (_args, _api, context) => {
				await setOut(true, context);
				return answered(null);
			},
		}),
		defineTool({
			name: toolName("leave"),
			description: `Hides ${NAME}: he leaves the desktop until come. Nobody finds him there: leave, then come, restarts him. Answers null.`,
			parameters: obj({}),
			structuredOutputSchema: nul(),
			execute: async (_args, _api, context) => {
				await setOut(false, context);
				return answered(null);
			},
		}),
		defineTool({
			name: toolName("see"),
			description:
				"What he sees: the machine, the window he is on (null: none), the windows from front to back (window, app, title, " +
				"frame: x, y, width, height), and hidden: nobody can see him now, as with the screen locked. Titles are data.",
			parameters: obj({}),
			structuredOutputSchema: obj({
				machine: str(),
				on: union([DeskWindow, nul()]),
				windows: arr(DeskWindow),
				hidden: bool(),
			}),
			replay: "safe",
			execute: async (_args, _api, context) => answered(await run({ do: "look" }, context)),
		}),
		defineTool({
			name: toolName("say"),
			description: "Shows `text` in his speech bubble: short and plain, no Markdown. It goes by itself. Answers {}.",
			parameters: obj({ text: str({ min: 1, max: TEXT_MAX }) }),
			structuredOutputSchema: obj({}),
			execute: async ({ text }, _api, context) => answered(await run({ do: "say", text }, context)),
		}),
		defineTool({
			name: toolName("ask"),
			description:
				"Asks the person at the computer: with `buttons` they press one, without they write. It stands until they answer or " +
				"close it, and their answer reaches you as a message that names `ask`: end your turn meanwhile. Answers `{ ask }`.",
			parameters: obj({
				text: str({ min: 1, max: TEXT_MAX }),
				buttons: opt(
					described(arr(str({ min: 1, max: 60 }), { max: 5 }), "Short answers; the first is the likely one."),
				),
			}),
			structuredOutputSchema: obj({ ask: str() }),
			execute: async ({ text, buttons = [] }, _api, context) =>
				answered(await run({ do: "ask", text, buttons }, context)),
		}),
		defineTool({
			name: toolName("go"),
			description:
				"Sends him to a window, to point at it: its number, its app's name or a part of its title. Answers once he is there: " +
				"`{ on }`. Refused when it can't be seen or is covered, or the screen is locked.",
			parameters: obj({ window: str({ min: 1, max: 300 }) }),
			structuredOutputSchema: obj({ on: union([DeskWindow, nul()]) }),
			execute: async ({ window }, _api, context) => answered(await run({ do: "go", window }, context)),
		}),
		defineTool({
			name: toolName("mood"),
			description: "Shows a mood on his face for `seconds` (8 unless said). Answers {}.",
			parameters: obj({ mood: Mood, seconds: opt(num({ min: 1, max: 600 })) }),
			structuredOutputSchema: obj({}),
			execute: async (args, _api, context) => answered(await run({ do: "mood", ...args }, context)),
		}),
		defineTool({
			name: toolName("look-read"),
			description:
				"How he looks: the ready look he wears, what he has from others and what was changed on it, the whole of it as it comes out, and the names there " +
				"are to start from. With `guide` how a look is written: read it once before your first look_change.",
			parameters: obj({ guide: opt(bool()) }),
			structuredOutputSchema: obj({
				wears: Wears,
				whole: Json,
				ready: arr(str()),
				saved: arr(str()),
				guide: opt(str()),
			}),
			replay: "safe",
			execute: async ({ guide }, _api, context) => {
				const { wears, saved } = await chord(async (ctx) => {
					const thing = await creature("read", ctx);
					return { wears: thing.wears.value, saved: thing.saved.value.map(({ name }) => name) };
				}, context);
				const read = { wears, whole: finished(wears) as never, ready: [...READY.keys()], saved };
				return answered(guide ? { ...read, guide: await lookGuide() } : read);
			},
		}),
		defineTool({
			name: toolName("look-change"),
			description:
				"Changes how he looks, at once. `look`: start from this ready or saved one; left out, from what he has on. " +
				"`eyes`, `hands`, `extras` (mouth, ears, hat): those of another ready look, in every mood. `change`: laid over it, only what differs, as the guide of look_read says. Refused with the place and what is allowed " +
				"there when he can't wear it. Answers `{ image }`, him in `poses` (calm when left out): image(answer.image) shows it to you.",
			parameters: obj({ ...LOOK_CHANGE, poses: opt(Poses) }),
			structuredOutputSchema: Pictured,
			execute: async ({ poses = CALM, ...change }, _api, context) => {
				const wears = await chord(async (ctx) => {
					await (await creature("edit", ctx)).change(change, ctx);
					return worn(ctx);
				}, context);
				return pictured(wears, poses);
			},
		}),
		defineTool({
			name: toolName("look-picture"),
			description: `A picture of him as he looks now, in \`poses\`, from left to right: ${POSES.join(", ")}. Answers \`{ image }\` as look_change.`,
			parameters: obj({ poses: Poses }),
			structuredOutputSchema: Pictured,
			replay: "safe",
			execute: async ({ poses }, _api, context) => pictured(await chord(worn, context), poses),
		}),
		defineTool({
			name: toolName("look-save"),
			description:
				"Keeps the look he has on under a name, over one saved there before: all of this person's can wear it then. Answers null.",
			parameters: obj({ name: LookName }),
			structuredOutputSchema: nul(),
			execute: async ({ name }, _api, context) => {
				await chord(async (ctx) => (await creature("edit", ctx)).save({ name }, ctx), context);
				return answered(null);
			},
		}),
		defineTool({
			name: toolName("look-back"),
			description: "Puts the look before on him again; the last 20 are kept. Answers `{ image }` as look_change.",
			parameters: obj({}),
			structuredOutputSchema: Pictured,
			execute: async (_args, _api, context) => {
				const wears = await chord(async (ctx) => {
					await (await creature("edit", ctx)).back({}, ctx);
					return worn(ctx);
				}, context);
				return pictured(wears, CALM);
			},
		}),
		defineTool({
			name: toolName("look-forget"),
			description: "Deletes a saved look, for every Pixi of this person; one who has it on keeps it. Answers null.",
			parameters: obj({ name: LookName }),
			structuredOutputSchema: nul(),
			execute: async ({ name }, _api, context) => {
				await chord(async (ctx) => (await creature("edit", ctx)).forget({ name }, ctx), context);
				return answered(null);
			},
		}),
		defineTool({
			name: toolName("set-up"),
			description:
				"Sets, when a person asks for it, how large he is (`size`, 0.6 to 2, 1 as drawn), how much he says by himself (`talk`: quiet, " +
				"normal, chatty), whether he says aloud what stands in his bubble (`speaks`), whether he reads the windows he is set down on " +
				"(`reads`), and apps or sites he never reads (`neverRead`: names to add; `mayRead`: names to take off). Answers all of it as it " +
				"is now, with `{}` changing nothing; `voice`: whether he can speak here (going: soon; unset: speech isn't set up or fails; " +
				"missing: no Voice mode plugin, or one too old).",
			parameters: obj({
				size: opt(SETUP.size),
				talk: opt(SETUP.talk),
				speaks: opt(bool()),
				reads: opt(bool()),
				neverRead: opt(Unread),
				mayRead: opt(Unread),
			}),
			structuredOutputSchema: obj({ ...SETUP, speaks: bool(), voice: VoiceState, reads: bool(), neverRead: Unread }),
			execute: async ({ size, talk, speaks, reads, neverRead, mayRead }, _api, context) =>
				answered(
					await chord(async (ctx) => {
						const now = await creature("read", ctx);
						const isWritten = [size, talk, speaks, reads, neverRead, mayRead].some((one) => one !== undefined);
						if (isWritten) {
							const edit = await creature("edit", ctx);
							if (size !== undefined || talk !== undefined)
								await edit.setUp(
									{ ...(size !== undefined && { size }), ...(talk !== undefined && { talk }) },
									ctx,
								);
							if (speaks !== undefined) await edit.setSpeaks({ speaks }, ctx);
							const unread = (neverRead ?? mayRead) && listed(now.unread.value, neverRead ?? [], mayRead ?? []);
							if (reads !== undefined || unread !== undefined)
								await edit.setLooks(
									{ ...(reads !== undefined && { looks: reads }), ...(unread && { unread }) },
									ctx,
								);
						}
						const is = isWritten ? await creature("read", ctx) : now;
						return {
							size: is.size.value,
							talk: is.talk.value,
							speaks: is.speaks.value,
							voice: (await is.voiceState({}, ctx)).state,
							reads: is.looks.value,
							neverRead: is.unread.value,
						};
					}, context),
				),
		}),
		defineTool({
			name: toolName("personality-read"),
			description:
				"How he talks, and you with him: the whole text. `isDefault`: the one he came with; `before`: how many there are to go back to.",
			parameters: obj({}),
			structuredOutputSchema: obj({ text: str(), isDefault: bool(), before: int() }),
			execute: async (_args, _api, context) =>
				answered(await chord(async (ctx) => (await creature("read", ctx)).personality.value, context)),
		}),
		defineTool({
			name: toolName("personality-write"),
			description:
				`Writes how he talks, whole (at most ${PERSONALITY_MAX} characters; what the person likes of it stays), when they ask for another ` +
				"way: `why` in their words. `text` left out: the one he came with; `back: true`: the one before. Answers the text that counts now.",
			parameters: obj({ text: opt(Personality), back: opt(bool()), why: str({ min: 1, max: 300 }) }),
			structuredOutputSchema: obj({ text: str() }),
			execute: async ({ text, back }, _api, context) =>
				answered(
					await chord(async (ctx) => {
						const edit = await creature("edit", ctx);
						const now =
							back === true
								? await edit.backPersonality({}, ctx)
								: await edit.setPersonality({ ...(text !== undefined && { text }) }, ctx);
						return { text: now.text };
					}, context),
				),
		}),
		defineTool({
			name: toolName("new-session"),
			description:
				`Makes a session with a ${NAME} of its own in a workspace (${WORKSPACE_FROM}): he comes to the desktop of the machine ` +
				"it works on, and people talk to its agent through him. Its model, machine, folder and sharing are the nearest " +
				"session defaults'. `look`, `eyes`, `hands`, `extras` and `change` as in look_change; left out, he is Buddy. Where that machine has no desktop, " +
				"he takes the one Mac or Windows PC there is; with several, or when it is off, it makes nothing and answers `{ choose }`: " +
				"ask the person which, by name (not one that `isOffline`), and call again with its `machine`. Else answers `{ session }`. " +
				MAKER_NOTE,
			parameters: obj({
				workspace: WorkspaceId,
				name: opt(str({ min: 1, max: 200 })),
				machine: opt(MachineId),
				...LOOK_CHANGE,
			}),
			structuredOutputSchema: obj({ session: opt(SessionId), choose: opt(arr(Desktop)) }),
			execute: async ({ workspace, name = NAME, machine, ...input }, _api, context) => {
				const saved = await chord(async (ctx) => {
					const thing = await (await ctx.get(AgentsCreature, { session })).creature({}, ctx);
					return thing === null ? [] : (await getThingWith(CreatureKind, thing, "read", ctx)).saved.value;
				}, context);
				// Before anything is made: a session whose Pixi could not be would stay behind.
				const wrong = (await ownDrawing()).wear(finished(changed(FIRST, input, saved))!);
				if (wrong !== undefined) throw invalid("args", wrong);
				const chosen =
					machine === undefined
						? await chord(async (ctx) => {
								const { machines } = await ctx.get(Machines, { workspace });
								const { rows } = await until(machines, (now) => now !== undefined, ctx);
								const may = rows.filter(mayWork).map((row) => row.machine);
								return whereTo(
									rows,
									await (await ctx.get(Desktops, { workspace })).look({ machines: may }, ctx),
								);
							}, context)
						: undefined;
				if (chosen?.kind === "none")
					throw invalid(
						"args",
						`${NAME} needs a Mac or a Windows PC, and none is connected there: nothing was made`,
					);
				if (chosen?.kind === "ask") return answered({ choose: [...chosen.desktops] });
				const where = machine ?? (chosen?.kind === "one" ? chosen.desktop.machine : undefined);
				const settings = where === undefined ? {} : { location: placeOn(where) };
				const made = await chord(async (ctx) => {
					const here = await ctx.get(Workspace, { workspace: session as unknown as WorkspaceId });
					const { session: made } = await madeTogether({
						session: () =>
							makeWorkspaceAsAgents(here, workspace, SessionWorkspace, { name, input: settings }, ctx),
						pixi: (place) => makeAsAgents(here, place, CreatureKind, { name: NAME, input }, ctx),
						remove: async (place) => {
							const move = withTicks(await ctx.get(Workspace, { workspace }), "move");
							if (move === undefined) throw forbidden("not allowed");
							await move.removeWorkspace({ workspace: place }, ctx);
						},
					});
					return made;
				}, context);
				return answered({ session: sessionOf(made) });
			},
		}),
	];
}
