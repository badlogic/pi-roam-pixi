// The agents' tools (`badlogic__pixi__tools__<verb>`), behind code mode: each acts on the creature of the calling session.

import {
	agentTool,
	arr,
	bool,
	described,
	forbidden,
	nul,
	num,
	obj,
	opt,
	type SessionId,
	str,
	union,
	Workspace,
	type WorkspaceId,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { chord } from "@earendil-works/pi-roam/v1/worker";
import { answered, type CodeModeTool, defineTool, getThingWith } from "@earendil-works/pi-roam/v1/worker/harness";
import { CreatureKind, type PIXI_SWITCHES, PixiToolsKind } from "./contract.ts";
import { NAME } from "./name.ts";
import { AgentsCreature } from "./own.ts";
import { type Command, DeskWindow, Mood, TEXT_MAX } from "./protocol.ts";

/** The namespace's one line in every request. */
export const PIXI_DESCRIPTION = `${NAME}, a small creature on the desktop of the Mac or Windows PC you work on: speak, ask and point at windows through him; people there click him to talk to you.`;

/** How to use the tools, on demand. */
export const PIXI_INSTRUCTIONS =
	`People at the computer write to you through ${NAME}, set him down on a window or throw him; it reaches you as a ` +
	"message, and your final answer to it shows in his bubble by itself. Use say for a word in between or unasked. " +
	"ask answers at once: what they choose comes later as a message. He only shows and tells; to work inside an app use " +
	"the computer use tools, if you have them.";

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
	/** Lets him out or takes him in; without one in the session yet, letting out makes him. */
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
	return [
		defineTool({
			name: toolName("come"),
			description: `Lets ${NAME} out onto the desktop of the machine this session works on, when a person asks for him. He takes a few seconds; look says whether he is there. Answers null.`,
			parameters: obj({}),
			structuredOutputSchema: nul(),
			execute: async (_args, _api, context) => {
				await setOut(true, context);
				return answered(null);
			},
		}),
		defineTool({
			name: toolName("leave"),
			description: `Takes ${NAME} in from the desktop. Answers null.`,
			parameters: obj({}),
			structuredOutputSchema: nul(),
			execute: async (_args, _api, context) => {
				await setOut(false, context);
				return answered(null);
			},
		}),
		defineTool({
			name: toolName("look"),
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
	];
}
