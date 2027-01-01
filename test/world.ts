// What the end-to-end tests share: a copy of the plugin a test server loads, his body without a desktop, and a hand.

import assert from "node:assert/strict";
import { appendFile, cp, mkdtemp, readdir, rm } from "node:fs/promises";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import {
	type Ctx,
	BACKGROUND_CONTEXT as context,
	idOf,
	type PiRoamPrincipal,
	type SessionId,
	ThingsList,
	until,
	Workspace,
	type WorkspaceId,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { Project } from "@earendil-works/pi-roam/v1/coding";
import { type MachineId, ThisDevice } from "@earendil-works/pi-roam/v1/environments";
import { inputAuthor, type Location, type LocationInput } from "@earendil-works/pi-roam/v1/harness";

import { makeThing, makeWorkspace, OneThing, Things } from "@earendil-works/pi-roam/v1/server";
import {
	AgentConversation,
	AgentKind,
	SessionDefaultsKind,
	SessionWorkspace,
} from "@earendil-works/pi-roam/v1/sessions";
import { SshHost } from "@earendil-works/pi-roam/v1/ssh";
import {
	callAnswer,
	ids,
	owner as machineOwner,
	type OpenedPage,
	openPage,
	type PagePerson,
	person as somebody,
	TEST_MODEL_PROVIDER,
	type TestServer,
	testModelProvider,
	testServer,
	within,
} from "@earendil-works/pi-roam/v1/testing";
import type { ConversationView, EntryRecord } from "@earendil-works/pi-roam/v1/web";
import { type CreatureId, CreatureKind, type FolderOn, type Whereabouts } from "../contract.ts";
import { KnownSystems } from "../own.ts";
import { FAKE_VOICE, fakeVoice, resetVoice } from "./fake-voice.ts";

const ROOT = fileURLToPath(new URL("../", import.meta.url));

/** The tools' names in a script, up to their verb. */
export const TOOLS = "tools.badlogic__pixi__tools__";

/** A code mode answer running `code`. */
export const script = (code: string): string => callAnswer("codemode", { code });

/** A folder with a copy of the plugin, and his body without a desktop for whoever starts one now. */
async function prepared(others: readonly string[] = []) {
	const folder = await mkdtemp(join(tmpdir(), "pixi-test-"));
	// The repository can't be a test server's plugin: Pi Roam's own plugins lie in its `node_modules`.
	const plugin = join(folder, "plugin");
	for (const name of await readdir(ROOT))
		if (
			["looks", "docs", "bodies", "voice", "drawing.wasm"].includes(name) ||
			(/\.(ts|tsx|json|css)$/.test(name) && name !== "package-lock.json")
		)
			await cp(join(ROOT, name), join(plugin, name), { recursive: true });
	process.env.PIXI_REAL_BODY = join(ROOT, "body/target/release/desktop-creature");
	process.env.PIXI_BODY_LINUX = join(ROOT, "test/body.mjs");
	process.env.PIXI_HANDS = join(folder, "hands.sock");
	if (!others.includes(FAKE_VOICE)) {
		// He requires that plugin; where a test says nothing of it, speech isn't set up.
		resetVoice();
		fakeVoice.state = "unasked";
	}
	return { folder, plugins: [plugin, TEST_MODEL_PROVIDER, ...new Set([FAKE_VOICE, ...others])] };
}

/** A server with the plugin, whose machine has the body without a desktop. */
export class World {
	readonly server: TestServer;
	readonly owner: PagePerson;
	readonly pi: WorkspaceId;
	readonly #folder: string;

	private constructor(server: TestServer, owner: PagePerson, pi: WorkspaceId, folder: string) {
		this.server = server;
		this.owner = owner;
		this.pi = pi;
		this.#folder = folder;
	}

	/** A world whose owner, or somebody else with `role` in Pi, has Pi's page open in a browser, on a desktop or a phone. */
	static async withPage(
		phone = false,
		others: readonly string[] = [],
		role?: "viewer" | "participant",
	): Promise<{ readonly world: World; readonly page: OpenedPage }> {
		const { folder, plugins } = await prepared(others);
		const viewport = phone ? { width: 390, height: 844, phone } : { width: 1300, height: 900, phone };
		const page = await openPage(
			{
				plugins,
				as: async (server, ctx) => {
					const owner = await machineOwner(server, ctx);
					if (role === undefined) return owner;
					const pi = await server.host.root(async (root) => (await root.get(Things, {})).pi({}, root), ctx);
					return somebody(server, { name: "Anna", in: [pi], role }, ctx);
				},
				viewport,
			},
			context,
		);
		return { world: await World.#on(page.server, await machineOwner(page.server, context), folder), page };
	}

	/** A world, with `others` as plugins beside. */
	static async open(others: readonly string[] = []): Promise<World> {
		const { folder, plugins } = await prepared(others);
		const server = await testServer({ plugins }, context);
		return World.#on(server, await machineOwner(server, context), folder);
	}

	static async #on(server: TestServer, owner: PagePerson, folder: string): Promise<World> {
		const pi = await server.host.root(async (ctx) => (await ctx.get(Things, {})).pi({}, ctx), context);
		return new World(server, owner, pi, folder);
	}

	/**
	 * How much was added to the session's system prompt, each time something of it came, changed or went, in characters. Before 1.13 the
	 * text itself is there; since then a reader is told its length alone.
	 */
	async prompts(session: SessionId): Promise<number[]> {
		type System = { readonly role: string; readonly content: unknown; readonly sections?: unknown };
		const all = await this.entries(session, () => true, "the conversation");
		return all.flatMap(({ model, ...entry }) => {
			const [system] = (model ?? []) as readonly unknown[] as readonly System[];
			if (system?.role !== "system") return [];
			const emptied =
				(entry as { readonly emptied?: { readonly chars: number } }).emptied ??
				(system as { readonly emptied?: { readonly chars: number } }).emptied;
			return [emptied?.chars ?? JSON.stringify([system.content, system.sections]).length];
		});
	}

	/** The session's subagents, each with how its run stands. */
	async subagents(session: WorkspaceId): Promise<[name: string, run: string][]> {
		return this.server.host.root(async (ctx) => {
			const things = await ctx.get(ThingsList, { workspace: session, kind: AgentKind.name, from: "" });
			const [row] = (await until(things.list, ({ rows }) => rows.length > 0, ctx)).rows;
			const agent = await ctx.get(AgentKind.contract, { workspace: session, thing: idOf(AgentKind, row!)! });
			const { rows } = await until(agent.subagents, (list) => list.rows.length > 0, ctx);
			return rows.map(({ name, run }) => [name, run.kind]);
		}, context);
	}

	/** Ends it; what the server reported. */
	async close(): Promise<readonly unknown[]> {
		const { errors } = this.server;
		await this.server.close(context);
		await rm(this.#folder, { recursive: true, force: true });
		return errors;
	}

	async as<T>(fn: (ctx: Ctx<PiRoamPrincipal>) => Promise<T>): Promise<T> {
		return (await this.server.client(this.owner, context)).root(fn, context);
	}

	/** A session that works on this machine, its agent answering `answers`. */
	async session(answers: readonly string[]): Promise<SessionId> {
		const { server, owner, pi } = this;
		const provider = await testModelProvider(server, { workspace: pi, by: owner, script: answers }, context);
		return server.host.root(async (ctx) => {
			const device = await ctx.get(OneThing, { kind: ThisDevice.name });
			const machine = ids.thing(
				await until(device.thing, (id) => id !== "", within("This device", ctx)),
				ThisDevice,
			);
			const input = {
				model: { provider, model: ids.model("faux-1"), thinking: "off" },
				location: { kind: "folder", location: { machine, folder: ids.folder(server.home) } },
			} as const;
			const by = { kind: "person", person: owner.person } as const;
			const made = await makeWorkspace(
				await ctx.get(Things, {}),
				SessionWorkspace,
				{ workspace: pi, name: "Desk", input, by },
				ctx,
			);
			return made.workspace as unknown as SessionId;
		}, context);
	}

	/** Lets the agents of `session` make things and sessions in Pi. */
	letMake(session: SessionId): Promise<void> {
		return this.as(async (ctx) => {
			const share = withTicks(await ctx.get(Workspace, { workspace: this.pi }), "share")!;
			await share.setRole({ party: { kind: "agent", session }, role: "admin" }, ctx);
		});
	}

	/** The creature of `session` once `test` holds of where he is. */
	where(session: SessionId, test: (where: Whereabouts) => boolean, what: string): Promise<Whereabouts> {
		return this.as(async (ctx) => {
			return until(withTicks(await creatureOf(session, ctx), "read")!.where, test, within(what, ctx));
		});
	}

	/**
	 * New sessions work on "Box" from now on, a computer without a desktop, and `others` are there besides this one: by name, off,
	 * their systems known from before. Answers this device.
	 */
	async usuallyOnABox(others: Readonly<Record<string, "macos" | "windows">>): Promise<MachineId> {
		const { server, owner, pi } = this;
		const by = { kind: "person", person: owner.person } as const;
		return server.host.root(async (ctx) => {
			const known = await ctx.get(KnownSystems, {});
			const things = await ctx.get(Things, {});
			// Nobody answers there.
			const input = {
				address: { host: "127.0.0.1", port: 1, user: "nobody" },
				hostKeys: [`ssh-ed25519 ${Buffer.from("\0\0\0\x0bssh-ed25519\0\0\0 ".padEnd(51, "k")).toString("base64")}`],
				signIn: { kind: "system" as const },
			};
			const computer = async (name: string, system: "macos" | "windows" | "none") => {
				const { thing } = await makeThing(things, SshHost, { workspace: pi, name, input, by }, ctx);
				await known.remember({ machine: thing, system }, ctx);
				return thing;
			};
			const machine = await computer("Box", "none");
			for (const [name, system] of Object.entries(others)) await computer(name, system);
			const defaults = await ctx.get(OneThing, { kind: SessionDefaultsKind.name });
			const thing = ids.thing(
				await until(defaults.thing, (id) => id !== "", within("defaults", ctx)),
				SessionDefaultsKind,
			);
			const held = await ctx.get(SessionDefaultsKind.contract, { workspace: pi, thing });
			await withTicks(held, "edit")!.setFields({ location: { kind: "scratch", machine } }, ctx);
			const device = await ctx.get(OneThing, { kind: ThisDevice.name });
			return ids.thing(await until(device.thing, (id) => id !== "", within("This device", ctx)), ThisDevice);
		}, context);
	}

	/** A project on this machine, below Pi. */
	project(name: string): Promise<WorkspaceId> {
		const { server, owner, pi } = this;
		return server.host.root(async (ctx) => {
			const by = { kind: "person", person: owner.person } as const;
			const input = { folder: server.home };
			const things = await ctx.get(Things, {});
			return (await makeWorkspace(things, Project, { workspace: pi, name, input, by }, ctx)).workspace;
		}, context);
	}

	/** Archives `session`, or restores it. */
	archive(session: SessionId, archived: boolean): Promise<void> {
		return this.as(async (ctx) => {
			const move = withTicks(await ctx.get(Workspace, { workspace: this.pi }), "move")!;
			await move.archiveWorkspace({ workspace: session as unknown as WorkspaceId, archived }, ctx);
		});
	}

	/** The place `session` is in. */
	parentOf(session: SessionId): Promise<WorkspaceId | null | undefined> {
		return this.as(async (ctx) => {
			const place = await ctx.get(Workspace, { workspace: session as unknown as WorkspaceId });
			const info = await until(place.info, (now) => now !== undefined, within("its place", ctx));
			return info.present ? info.parent : undefined;
		});
	}

	/** The id of the creature of `session`. */
	creature(session: SessionId): Promise<CreatureId> {
		return this.as((ctx) => creatureIdOf(session, ctx));
	}

	/** Lets the creature of `session` out, or takes him in, as the owner. */
	async setOut(session: SessionId, out: boolean): Promise<void> {
		await this.edit(session, (edit, ctx) => edit.setOut({ out }, ctx));
	}

	/** What `read` finds on the creature of `session`, as the owner sees him. */
	read<T>(session: SessionId, read: (creature: Seen) => Promise<T>): Promise<T> {
		return this.as(async (ctx) => {
			const seen = await seenOf(session, ctx);
			await until(seen.saved, (now) => now !== undefined, within("what he is", ctx));
			return read(seen);
		});
	}

	/** The folders the creature of `session` remembers, once they pass `test`. */
	folders(session: SessionId, test: (folders: readonly FolderOn[]) => boolean): Promise<readonly FolderOn[]> {
		return this.as(async (ctx) =>
			until(
				withTicks(await creatureOf(session, ctx), "read")!.folders,
				(now) => now !== undefined && test(now),
				within("his folders", ctx),
			),
		);
	}

	/** Has `session` work in `folder` of this machine from now on, as the owner. */
	worksIn(session: SessionId, folder: string): Promise<void> {
		return this.#moves(session, (now) => ({ machine: now!.machine, folder }));
	}

	/** The session of `session` works on no machine from now on. */
	worksNowhere(session: SessionId): Promise<void> {
		return this.#moves(session, () => null);
	}

	#moves(session: SessionId, to: (now: Location | null) => LocationInput | null): Promise<void> {
		return this.as(async (ctx) => {
			const workspace = session as unknown as WorkspaceId;
			const things = await ctx.get(ThingsList, { workspace, kind: AgentKind.name, from: "" });
			const [row] = (await until(things.list, (list) => list.rows.length > 0, within("the agent's row", ctx))).rows;
			const agent = await ctx.get(AgentKind.contract, { workspace, thing: idOf(AgentKind, row!)! });
			const now = await until(agent.location, (place) => place !== undefined, within("where it works", ctx));
			const conversation = (await until(agent.main, (main) => main != null, within("the main one", ctx)))!;
			await withTicks(agent, "configure")!.moveLocation({ conversation, location: to(now ?? null) }, ctx);
		});
	}

	/** Makes a creature in `session`, as the owner. */
	makePixi(session: SessionId): Promise<void> {
		return this.as(async (ctx) => {
			const place = withTicks(await ctx.get(Workspace, { workspace: session as unknown as WorkspaceId }), "make")!;
			await place.makeThing({ kind: CreatureKind.name, name: "Pixi", input: {} }, ctx);
		});
	}

	/** Somebody else who may work in `session` makes a creature there; answers how to take that right from them again. */
	async somebodysPixi(session: SessionId): Promise<() => Promise<void>> {
		const { server } = this;
		const workspace = session as unknown as WorkspaceId;
		const anna = await somebody(server, { name: "Anna", in: [this.pi], role: "editor" }, context);
		const client = await server.client(anna, context);
		await client.root(async (ctx) => {
			const place = withTicks(await ctx.get(Workspace, { workspace }), "make")!;
			await place.makeThing({ kind: CreatureKind.name, name: "Pixi", input: {} }, ctx);
		}, context);
		return () =>
			this.as(async (ctx) => {
				const share = withTicks(await ctx.get(Workspace, { workspace: this.pi }), "share")!;
				await share.setRole({ party: { kind: "person", person: anna.person }, role: "viewer" }, ctx);
			});
	}

	/** The plugin is replaced by another version of itself, as an update does. */
	async update(): Promise<void> {
		await appendFile(join(this.#folder, "plugin/server.ts"), "\nexport const ANOTHER = true;\n");
		const { stopped } = await this.server.apply(context);
		assert.equal(stopped, undefined);
	}

	/** Does something to the creature of `session` as the owner. */
	edit<T>(session: SessionId, act: (edit: Edit, ctx: Ctx<PiRoamPrincipal>) => Promise<T>): Promise<T> {
		return this.as(async (ctx) => {
			return act(await editOf(session, ctx), ctx);
		});
	}

	/** Runs `fn` on the main conversation of `session` as the owner. */
	async #main<T>(session: SessionId, fn: (feed: Feed, ctx: Ctx<PiRoamPrincipal>) => Promise<T>): Promise<T> {
		return this.as(async (ctx) => fn(await feedOf(session, ctx), ctx));
	}

	/** Writes `text` to the agent of `session` on Pi's page. */
	say(session: SessionId, text: string): Promise<void> {
		return this.#main(session, async (feed, ctx) => {
			await withTicks(feed, "send")!.submit(
				{ parts: [text], whenBusy: "followUp", requestId: crypto.randomUUID() as never },
				ctx,
			);
		});
	}

	/** The main conversation of `session` once `test` holds of its entries. */
	entries(session: SessionId, test: (entries: readonly EntryRecord[]) => boolean, what: string) {
		return this.#main(session, async (feed, ctx) => {
			const of = (value: unknown) => (value as ConversationView | null)?.entries ?? [];
			return of(await until(withTicks(feed, "read")!.view, (value) => test(of(value)), within(what, ctx)));
		});
	}
}

/** The creature of `session`, once it is there. */
async function creatureOf(session: SessionId, ctx: Ctx<PiRoamPrincipal>) {
	const workspace = session as unknown as WorkspaceId;
	return ctx.get(CreatureKind.contract, { workspace, thing: await creatureIdOf(session, ctx) });
}

async function creatureIdOf(session: SessionId, ctx: Ctx<PiRoamPrincipal>): Promise<CreatureId> {
	const workspace = session as unknown as WorkspaceId;
	const held = await ctx.get(ThingsList, { workspace, kind: CreatureKind.name, from: "here" });
	const { rows } = await until(held.list, (list) => list.rows.length > 0, within("the creature", ctx));
	return idOf(CreatureKind, rows[0]!)!;
}

/** The creature as somebody who may see it has it. */
type Seen = Awaited<ReturnType<typeof seenOf>>;
const seenOf = async (session: SessionId, ctx: Ctx<PiRoamPrincipal>) =>
	withTicks(await creatureOf(session, ctx), "read")!;

/** What somebody who may change the creature does with it. */
type Edit = Awaited<ReturnType<typeof editOf>>;
const editOf = async (session: SessionId, ctx: Ctx<PiRoamPrincipal>) =>
	withTicks(await creatureOf(session, ctx), "edit")!;

type Feed = Awaited<ReturnType<typeof feedOf>>;

async function feedOf(session: SessionId, ctx: Ctx<PiRoamPrincipal>) {
	const workspace = session as unknown as WorkspaceId;
	const things = await ctx.get(ThingsList, { workspace, kind: AgentKind.name, from: "" });
	const [row] = (await until(things.list, (list) => list.rows.length > 0, within("the agent's row", ctx))).rows;
	const agent = await ctx.get(AgentKind.contract, { workspace, thing: idOf(AgentKind, row!)! });
	const main = (await until(agent.main, (key) => key !== null, within("the agent's main", ctx)))!;
	return ctx.get(AgentConversation, { session, conversation: main });
}

/** Whether `entry` is a message the plugin brought. */
export function isPixis(entry: EntryRecord): boolean {
	const author = inputAuthor(entry);
	return author?.kind === "plugin" && author.plugin === "badlogic.pixi";
}

/** What the last script in `entries` answered: its JSON, or the text it failed with. */
export function answerOf(entries: readonly EntryRecord[]): unknown {
	const [result] = (entries.findLast(({ kind }) => kind === "pi.tool-result")?.model ?? []) as readonly {
		readonly content: readonly { readonly type: string; readonly text?: string }[];
	}[];
	const text = result?.content.findLast(({ type }) => type === "text")?.text ?? "";
	return text.startsWith("{") ? JSON.parse(text) : text;
}

/** What he shows: his place, his look, his bubble. */
export type Shown = {
	readonly face: string;
	readonly at: readonly [number, number] | null;
	readonly wears: string | null;
	readonly work: string | null;
	readonly speaks: boolean;
	/** How talking and dictating stand, and the light at him while his bubble is closed. */
	readonly talk: { readonly mode: string; readonly mic: boolean; readonly voice: boolean; readonly phase: string };
	readonly light: string | null;
	/** What he does on the side, in lines. */
	readonly asides: readonly string[];
	readonly bubble: {
		readonly mine: string;
		readonly text: string;
		readonly thinks: boolean;
		readonly hint: string | null;
		readonly draft: string;
		readonly mode: string;
		readonly buttons: readonly string[];
	} | null;
};

/** Does what a person at the computer would. */
export async function hand(...acts: readonly object[]): Promise<void> {
	const socket = connect(process.env.PIXI_HANDS!);
	for (const act of acts) socket.write(`${JSON.stringify(act)}\n`);
	await new Promise<void>((done) => {
		socket.end(() => done());
	});
}

/** What he shows once `test` holds of it. */
export async function shown(test: (shown: Shown) => boolean, what: string): Promise<Shown> {
	const socket = connect(process.env.PIXI_HANDS!);
	const lines = createInterface({ input: socket })[Symbol.asyncIterator]();
	try {
		let last: Shown | undefined;
		for (let left = 200; left > 0; left--) {
			socket.write('{"state":true}\n');
			last = JSON.parse((await lines.next()).value) as Shown;
			if (test(last)) return last;
			await new Promise((resolve) => setTimeout(resolve, 100));
		}
		throw new Error(`never: ${what}; last ${JSON.stringify(last)}`);
	} finally {
		socket.destroy();
	}
}
