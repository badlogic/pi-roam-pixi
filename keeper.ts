// Keeps every creature that is out on the desktop of the machine its session works on: starts his body there, follows the
// session to another machine, starts him again when he ended, and carries what happens to him into the session and the
// agent's answer back into his bubble. He goes where the session's agents may work, no further: their Work on the machine
// is read before he comes, and he leaves when it goes.

import { join } from "node:path";
import {
	type Context,
	type Ctx,
	callerKeyOf,
	contribute,
	type FacetHost,
	idOf,
	invalid,
	type PersonId,
	type PiRoamPrincipal,
	reportWarning,
	SelectionList,
	type SessionId,
	sessionOf,
	sleep,
	ThingsList,
	until,
	uuidv7,
	type Watchable,
	type WorkspaceId,
	withAbortSignal,
	withCancel,
	withTicks,
} from "@earendil-works/pi-roam/v1";
import { Machine, type MachineId } from "@earendil-works/pi-roam/v1/environments";
import { Gives, ServerRuntime, Things } from "@earendil-works/pi-roam/v1/server";
import { MachineConnections, machineDenial, reachMachine } from "@earendil-works/pi-roam/v1/server/environments";
import { AgentKind, SessionControl } from "@earendil-works/pi-roam/v1/sessions";
import { bodyFile } from "./body-file.ts";
import { Body, BodyRefused } from "./body-process.ts";
import { COMPUTER_TOOLS } from "./computer-door.ts";
import { type CreatureId, CreatureKind, Creatures, type Talk, type Whereabouts } from "./contract.ts";
import { Conversation, type Ended, OFF, type Switches } from "./conversation.ts";
import { Eyes } from "./eyes.ts";
import { isUnread, lookText, SAME_MS } from "./look-at.ts";
import { finished } from "./looks.ts";
import { messages } from "./messages.ts";
import { NAME } from "./name.ts";
import { CreatureState, KnownSystems } from "./own.ts";
import { pixiPlugin } from "./plugin.ts";
import { type BodyEvent, type Command, type DroppedOn, KIND } from "./protocol.ts";
import { SaidError } from "./said-error.ts";
import { findSystem, install } from "./systems.ts";
import { type Part, reportSilence, Voice } from "./voice.ts";
import { type DoorNow, isOutdated, voiceStateAt } from "./voice-door.ts";
import { bubbleText, messageOf, spokenText } from "./words.ts";
import { type Aside, asidesOf, endOf, type Work, workOf } from "./work.ts";

/** How long until he tries again to come out, longer each time. */
const AGAIN_MS = 5_000;
const AGAIN_MAX_MS = 5 * 60_000;
/** He stood this long: the next failure starts from the short wait again. */
const STOOD_MS = 60_000;
/** A session that has not told within this long where it works is worth a line in the log. */
const SLOW_MS = 20_000;
/** How often the session is asked whether its agent is done, while it works on something he brought. */
const LOOK_MS = 700;
/** How long a sign over him stays at least: tools can be quicker than an eye. */
const SIGN_MS = 1_000;
/** Thrown again within this long, the agent hears nothing of it: his body shows enough. */
const THROWN_MS = 2 * 60_000;
/** How often it is looked whether there is speech, where there is some and where there isn't. */
const CAN_MS = 5 * 60_000;
const CANNOT_MS = 30_000;
/** What his empty field says. */
const HINT = `Message ${NAME}…`;

/** What he says when a conversation ended by itself. */
const WHY: Readonly<Record<Ended, string>> = {
	page: "Somebody talks or dictates in Pi, so I stopped here. When that is off, click me and turn it on again.",
	missing:
		"I can't talk: I need the Voice mode plugin for it, and it isn't here or is turned off. In Global's Settings, under Plugins, turn it on or add git:github.com/badlogic/pi-roam-voice. You can always write to me.",
	outdated:
		"I can't talk yet: the Voice mode plugin is too old for me, I need 0.4.3 or newer. Update it in Global's Settings, under Plugins. You can always write to me.",
	going: "I can't talk yet: speech is still being set up on this Pi. Try again in a few minutes, and write to me meanwhile.",
	unset: "I can't talk yet: speech isn't set up on this Pi, or it doesn't run. An Admin of Global sees to that in Global's Settings, under Speech service. You can always write to me.",
	taken: "Somebody else talks with this agent just now. Try again when they are done.",
	gone: "The speech service went away. Try again in a moment.",
	denied:
		"I'm not allowed to hear you: this computer's privacy settings have a switch for me at Microphone. You can always write to me.",
	microphone: "I can't find a microphone here. You can always write to me.",
	mayNot: "You may no longer write to this session, so I stopped here.",
	failed: "That didn't work. Try again, or write to me.",
};

/** The most of his voice in one frame, in bytes: a whole number of samples, far below what his body takes at once. */
const PIECE = 1 << 18;

/** What he says of a window he doesn't read. */
const PRIVATE = "I don't look at this one: it's private.";

/** A creature on a desktop now. */
type Out = {
	readonly body: Body;
	/** Says `text` aloud where he is set to. */
	readonly speak: (text: string) => void;
	readonly voice: Voice;
	readonly conversation: Conversation;
	/** The session, and whether there is speech there, as his body was told last. */
	readonly place: WorkspaceId;
	can: boolean;
	readonly machine: string;
	readonly questions: Map<string, string>;
	/** How much he says by himself, now. */
	readonly talk: () => Talk;
	/** The agent works on something he brought: until its answer is in his bubble. */
	following: Promise<void> | undefined;
	/** What the person said last, for over the answer. */
	mine: string;
	/** What he shows of the session's work now. */
	work: Work | undefined;
	thrownAt: number;
	/** The window he looked at last, and when. */
	lookedAt: { readonly window: number; readonly title: string; readonly at: number } | undefined;
	/** Whether he looks at what he is set down on, and whose windows he doesn't read. */
	readonly looks: () => { readonly looks: boolean; readonly unread: readonly string[] };
	/** Whether the session's agents have the Computer use plugin's tools. */
	readonly reads: () => boolean;
	readonly machineId: MachineId;
};

/** The server's one keeper. */
export class Keeper {
	readonly #out = new Map<SessionId, Out>();
	readonly #lives = new Map<CreatureId, { readonly session: WorkspaceId; readonly end: () => void }>();
	readonly #runtime: () => ServerRuntime;
	readonly #connections: () => Parameters<typeof reachMachine>[1];

	readonly #door: DoorNow;

	constructor(door: DoorNow, runtime: () => ServerRuntime, connections: () => Parameters<typeof reachMachine>[1]) {
		this.#door = door;
		this.#runtime = runtime;
		this.#connections = connections;
	}

	/** Begins, changes or ends talking or dictating, as somebody did at his bubble. */
	#converse(out: Out, switches: Switches): void {
		const isHis = out.can;
		out.voice.stop();
		void this.#runtime()
			.host.root(async (root) => {
				if (!out.can) {
					// His body only asks: it opens no microphone where nobody would hear it.
					const door = this.#door();
					const state = isOutdated(door) ? "outdated" : await voiceStateAt(door, out.place, root);
					if (state !== "ready") return out.body.tell({ do: "say", text: WHY[state], hint: HINT });
					out.can = true;
				}
				out.conversation.set(switches, isHis, root);
				// What it reads of the session ends with this root.
				await out.body.ended;
			}, this.#background())
			.catch(() => {});
	}

	/** Asks the creature of `session` for `command`; what he answers. */
	async run(session: SessionId, command: Command, ctx: Context): Promise<Readonly<Record<string, unknown>>> {
		const out = this.#out.get(session);
		if (out === undefined)
			throw invalid(
				"args",
				`${NAME} is not on a desktop now: show him with come, or see his page in this session for what is in the way`,
			);
		switch (command.do) {
			case "say":
				out.speak(command.text);
				// What he says aloud in a talk doesn't open his bubble.
				if (out.conversation.isAloud)
					return out.body.ask(
						{ do: "show", mine: "", text: bubbleText(command.text), thinks: false, open: false },
						ctx,
					);
				return out.body.ask({ do: "say", text: bubbleText(command.text), hint: HINT }, ctx);
			case "ask": {
				const ask = uuidv7();
				out.questions.set(ask, command.text);
				out.speak(command.text);
				await out.body.ask({ ...command, ask, hint: HINT }, ctx);
				return { ask };
			}
			case "mood":
				return out.body.ask({ seconds: 8, ...command }, ctx);
			case "look":
				return { machine: out.machine, ...(await out.body.ask(command, ctx)) };
			case "go":
				return out.body.ask(command, ctx);
		}
	}

	/** Follows every creature there is until `ctx` ends. */
	async keep(ctx: Ctx<PiRoamPrincipal>): Promise<void> {
		const pi = await (await ctx.get(Things, {})).pi({}, ctx);
		const { list } = await ctx.get(SelectionList, {
			screen: pixiPlugin.id("keeper"),
			selection: Creatures.name,
			workspace: pi,
		});
		// A list has a value only while something follows it: one watch, for as long as he keeps.
		const watch = await list.watch(ctx);
		const look = async () => {
			// The Selection's rows are creatures.
			const now = new Map(list.value.rows.map(({ row, parent }) => [row as unknown as CreatureId, parent]));
			for (const [creature, life] of this.#lives) if (now.get(creature) !== life.session) life.end();
			for (const [creature, session] of now) if (!this.#lives.has(creature)) this.#begin(creature, session, ctx);
		};
		watch.start(look);
		await look();
		try {
			const { abortSignal: signal } = ctx;
			await new Promise<void>((end) => signal?.addEventListener("abort", () => end(), { once: true }));
		} finally {
			void watch.stop();
			for (const life of this.#lives.values()) life.end();
		}
	}

	#begin(creature: CreatureId, session: WorkspaceId, ctx: Context): void {
		const { context, cancel } = withCancel(ctx);
		this.#lives.set(creature, {
			session,
			end: () => {
				this.#lives.delete(creature);
				cancel();
			},
		});
		void this.#live(creature, session, context);
	}

	/** One creature's life: out where his session works, for as long as he is to be out. */
	async #live(creature: CreatureId, place: WorkspaceId, context: Context): Promise<void> {
		let wait = AGAIN_MS;
		const isOver = () => context.abortSignal?.aborted === true;
		while (!isOver()) {
			const since = Date.now();
			try {
				await this.#runtime().host.root((root) => this.#stay(creature, place, root), context);
				wait = AGAIN_MS;
			} catch (error) {
				if (isOver()) return;
				if (Date.now() - since > STOOD_MS) wait = AGAIN_MS;
				await this.#says(creature, { kind: "stuck", machine: "", why: whyOf(error) }, context);
				if (!(error instanceof SaidError)) reportWarning(`pixi: ${creature}: ${whyOf(error)}`, context);
				await sleep(wait, context).catch(() => {});
				wait = Math.min(wait * 2, AGAIN_MAX_MS);
			}
		}
	}

	/** One stay: until he is taken in, the session works elsewhere, its agents lose the machine, or he ends. */
	async #stay(creature: CreatureId, place: WorkspaceId, root: Ctx<PiRoamPrincipal>): Promise<void> {
		const slow = setTimeout(
			() => console.log(`[pixi where ${creature.slice(-8)}] still waits for his session to answer`),
			SLOW_MS,
		);
		root.abortSignal?.addEventListener("abort", () => clearTimeout(slow), { once: true });
		const thing = await root.get(CreatureKind.contract, { workspace: place, thing: creature });
		const shown = withTicks(thing, "read");
		const session = sessionOf(place);
		const agents = await root.get(ThingsList, { workspace: place, kind: AgentKind.name, from: "" });
		const [row] = (await until(agents.list, ({ rows }) => rows.length > 0, root)).rows;
		const agent = await root.get(AgentKind.contract, { workspace: place, thing: idOf(AgentKind, row!)! });
		if (shown === undefined) throw new Error("his thing can't be read");
		void this.#remembers(creature, agent, root).catch((error) => {
			if (root.abortSignal?.aborted !== true)
				reportWarning(`pixi: ${creature} can't remember where his session works: ${whyOf(error)}`, root);
		});
		const isOut = await until(shown.out, (out) => out !== undefined, root);
		if (!isOut) {
			clearTimeout(slow);
			await this.#says(creature, { kind: "away", machine: "", why: "" }, root);
			await until(shown.out, (out) => out, root);
		}
		const location = await until(agent.location, (now) => now !== undefined, root);
		clearTimeout(slow);
		if (location === null) throw new SaidError("this session works on no machine", messages.message("noMachine"));
		const { machine } = location;

		// Whether the session's agents may work there, now and as long as he stays.
		const caller = { kind: "agent", session } as const;
		const { answers } = await root.get(Gives, { workspace: place, callerKey: callerKeyOf(caller) });
		const denied = () => {
			const answer = answers.value[machine];
			return machineDenial(machine, caller, answer?.implements === Machine.name ? answer : undefined);
		};
		await until(answers, (now) => now !== undefined, root);
		const no = denied();
		if (no !== undefined) throw new Error(no.text);

		const name = answers.value[machine]?.name ?? machine;
		await this.#says(creature, { kind: "coming", machine: name, why: "" }, root);
		const out = await this.#come(
			session,
			machine,
			place,
			name,
			() => shown.talk.value,
			() => shown.speaks.value,
			() => shown.key.value,
			() => ({ looks: shown.looks.value, unread: shown.unread.value }),
			() => Object.values(answers.value).some(({ kind, ticks }) => kind === COMPUTER_TOOLS && ticks.includes("use")),
			creature,
			String(await until(agent.main, (main) => main !== null, root)),
			root,
		);
		// Whatever comes first ends the stay; the others end with it.
		const { context, cancel } = withCancel(root);
		try {
			await until(shown.wears, (now) => now !== undefined, context);
			const dress = () =>
				out.body.ask({ do: "wear", look: finished(shown.wears.value), size: shown.size.value }, context);
			await dress();
			this.#out.set(session, out);
			await this.#says(creature, { kind: "here", machine: name, why: "" }, root);
			const changes = async (what: "wears" | "size"): Promise<undefined> => {
				for (let last = shown[what].value; ; ) {
					const watched: Watchable<unknown> = shown[what];
					last = (await until(watched, (now) => now !== last, context)) as typeof last;
					// Refused, he keeps what he has on; that he can't wear it was said to whoever put it on.
					await dress().catch((error) => {
						if (!(error instanceof BodyRefused)) throw error;
					});
				}
			};
			/** Switched off, he stops in the middle of a word. */
			const quiets = async (): Promise<undefined> => {
				for (;;) {
					await until(shown.speaks, (now) => !now, context);
					out.voice.stop();
					await until(shown.speaks, (now) => now, context);
				}
			};
			// What the session does is nice to see: whatever goes wrong with it, he stays.
			void this.#showWorks(agent, out, context).catch((error) => {
				if (context.abortSignal?.aborted !== true)
					reportWarning(`pixi: ${creature} can't show what the session does: ${whyOf(error)}`, root);
			});
			/** Whether there is speech here, and which key mutes the microphone: his body has to know. */
			const tells = async (): Promise<undefined> => {
				for (;;) {
					const can = (await voiceStateAt(this.#door(), place, root)) === "ready";
					out.can = can;
					const key = shown.key.value;
					if (out.conversation.mode === "write") out.body.tell({ do: "talk", can, ...OFF, key });
					const { context: turn, cancel: stop } = withCancel(context);
					await Promise.race([
						sleep(can ? CAN_MS : CANNOT_MS, turn),
						until(shown.key, (now) => now !== key, turn),
					]).finally(stop);
				}
			};
			void tells().catch(() => {});
			/** Whether he is to look at what he is set down on. */
			const looks = async (): Promise<undefined> => {
				for (;;) {
					const on = shown.looks.value;
					out.body.tell({ do: "looks", on });
					await until(shown.looks, (now) => now !== on, context);
				}
			};
			await until(shown.looks, (now) => now !== undefined, context);
			void this.#showAsides(agent, out, context).catch((error) => {
				if (context.abortSignal?.aborted !== true)
					reportWarning(`pixi: ${creature} can't show what he does on the side: ${whyOf(error)}`, root);
			});
			const ended = await Promise.race([
				changes("wears"),
				changes("size"),
				quiets(),
				looks(),
				out.body.ended,
				until(shown.out, (now) => !now, context).then(() => undefined),
				until(agent.location, (now) => now?.machine !== machine, context).then(() => undefined),
				until(answers, () => denied() !== undefined, context).then(() => undefined),
			]);
			if (ended !== undefined) throw new Error(ended);
		} finally {
			this.#out.delete(session);
			cancel();
			out.body.close();
		}
	}

	/** Puts his program on the machine, where it isn't there yet, and starts it. */
	async #come(
		session: SessionId,
		machine: MachineId,
		place: WorkspaceId,
		name: string,
		talk: () => Talk,
		speaks: () => boolean,
		key: () => string,
		looks: Out["looks"],
		reads: Out["reads"],
		creature: CreatureId,
		conversation: string,
		root: Ctx<PiRoamPrincipal>,
	): Promise<Out> {
		const host = await reachMachine(await root.get(Things, {}), this.#connections(), place, machine, root);
		if (host === undefined) throw new SaidError(`${name} can't be reached`, messages.message("unreachable", name));
		const system = await findSystem(host, name, root);
		await (await root.get(KnownSystems, {})).remember({ machine, system: system.name }, root);
		const { hash, bytes } = await bodyFile(system.name, join(this.#runtime().dataDir, pixiPlugin.name));
		const path = await install(host, system, hash, bytes, root);
		const kept = await root.get(CreatureState, { creature });
		const whose = { workspace: place, conversation, person: await kept.owner({}, root) };
		// From here on nothing waits: whoever called takes him away again, and knows of him only once this is back.
		let out: Out | undefined;
		const body = await Body.start(
			host,
			path,
			(event) => {
				if (out !== undefined) void this.#happened(session, out, event);
			},
			(samples) => out?.conversation.hear(samples),
		);
		const ears = {
			play: (rate: number, samples: Uint8Array) => {
				for (let at = 0; at < samples.length; at += PIECE)
					body.send(KIND.voice, rate, samples.subarray(at, at + PIECE));
			},
			hush: () => body.tell({ do: "hush" }),
		};
		const part: Part = (fn, during) => this.#runtime().host.root(fn, withAbortSignal(during, this.#background()));
		const voice = new Voice({
			door: this.#door,
			session,
			person: whose.person as PersonId,
			ears,
			part,
			failed: (error) => reportSilence(error, root),
		});
		/** The last answer his bubble opened for: closed again, it stays so. */
		let opened = "";
		const talked = new Conversation({
			door: this.#door,
			whose,
			session,
			ears,
			sets: (now) => body.tell({ do: "talk", can: true, ...now, key: key() }),
			shows: (phase) => body.tell({ do: "phase", phase }),
			// Muted, his answer would be lost in a closed bubble: it opens once the answer is whole.
			exchange: (mine, text, thinks, isDone) => {
				const open = isDone && text !== "" && text !== opened && !talked.isAloud;
				if (open) opened = text;
				body.tell({ do: "show", mine, text: bubbleText(text), thinks, open });
			},
			dictated: (text, done) => body.tell({ do: "dictated", text, done }),
			send: (words, requestId) => this.#bring(session, out!, spokenText(words), requestId, words),
			part,
			ended: (why) => body.tell({ do: "say", text: WHY[why], hint: HINT }),
		});
		void body.ended.then(() => {
			voice.stop();
			talked.close();
		});
		const speak = (text: string) => {
			if (talked.mode === "talk") talked.say(text);
			else if (speaks()) voice.say(text);
		};
		out = {
			body,
			voice,
			conversation: talked,
			place,
			can: false,
			speak,
			machine: name,
			questions: new Map(),
			talk,
			following: undefined,
			mine: "",
			work: undefined,
			thrownAt: 0,
			lookedAt: undefined,
			looks,
			reads,
			machineId: machine,
		};
		return out;
	}

	/** Something happened to him: the session's agent hears of it. */
	async #happened(session: SessionId, out: Out, event: BodyEvent): Promise<void> {
		if (event.event === "mic") return out.conversation.mic(event.is);
		if (event.event === "talk") {
			const { mode, mic, voice } = event;
			return this.#converse(out, { mode, mic, voice });
		}
		// Whoever writes has heard enough; a click only opens and closes his bubble.
		if (event.event === "said" || event.event === "answered" || event.event === "hushed") {
			out.voice.stop();
			out.conversation.cut(event.event);
			if (event.event === "said") out.conversation.typed(event.text);
		}
		if (event.event === "thrown") {
			if (out.talk() === "quiet") return;
			if (Date.now() - out.thrownAt < THROWN_MS) return;
			out.thrownAt = Date.now();
		}
		if (event.event === "stopped") return this.#stops(session, event.id);
		if (event.event === "dropped") return this.#looksAt(session, out, event.window);
		const text = messageOf(event, out.machine, out.questions);
		if (event.event === "answered") out.questions.delete(event.ask);
		if (text === undefined) return;
		try {
			await this.#bring(session, out, text, uuidv7(), event.event === "said" ? event.text : "");
		} catch (error) {
			showWork(out, undefined, false);
			out.body.tell({ do: "say", text: "That didn't reach the session. Have a look in Pi.", hint: HINT });
			reportWarning(`pixi: a message of ${session}'s did not arrive: ${whyOf(error)}`, this.#background());
		}
	}

	/** Reads the window somebody set him down on, and has the agent say what it makes of it. He looks at it already. */
	async #looksAt(session: SessionId, out: Out, on: DroppedOn): Promise<void> {
		const { looks, unread } = out.looks();
		const last = out.lookedAt;
		const now = { window: on.window, title: on.title, at: Date.now() };
		const isSame = last?.window === on.window && last.title === on.title && now.at - last.at < SAME_MS;
		if (!looks || isSame) return this.#looksAway(out);
		out.lookedAt = now;
		const says = (text: string) => {
			this.#looksAway(out);
			out.body.tell({ do: "say", text, hint: HINT });
		};
		if (isUnread(on, unread)) return says(PRIVATE);
		try {
			const since = Date.now();
			const look = !out.reads()
				? { why: "this session's agents don't have the Computer use plugin's tools" }
				: await this.#runtime().host.root(async (root) => {
						const eyes = await root.get(Eyes, { session });
						return eyes.read({ machine: out.machineId, app: String(on.pid), window: String(on.window) }, root);
					}, this.#background());
			const text = lookText(on, out.machine, look);
			if (text === undefined) return says(PRIVATE);
			console.log(
				`[pixi look ${session.slice(-8)}] ${on.app}: read in ${Date.now() - since} ms, ${look.answer?.length ?? 0} characters, told in ${text.length}${look.why === undefined ? "" : `, not read: ${look.why}`}`,
			);
			out.conversation.typed("");
			await this.#bring(session, out, text, uuidv7(), "");
		} catch (error) {
			this.#looksAway(out);
			reportWarning(`pixi: he could not look at a window for ${session}: ${whyOf(error)}`, this.#background());
		}
	}

	/** He no longer looks at it, unless the session works. */
	#looksAway({ body, work }: Out): void {
		body.tell(work === undefined ? { do: "busy", on: false } : { do: "busy", on: true, work });
	}

	/**
	 * Brings the session's agent `text`, and once it is there its answer into his bubble, under `mine`, what the person said;
	 * resolves when it arrived.
	 */
	async #bring(session: SessionId, out: Out, text: string, requestId: string, mine: string): Promise<void> {
		out.mine = mine;
		const since = Date.now();
		const arrived = Promise.withResolvers<void>();
		this.#runtime()
			.host.root(async (root) => {
				const control = await root.get(SessionControl, { session });
				const author = { kind: "plugin", plugin: pixiPlugin.name, name: NAME } as const;
				await control.send({ text, author, requestId, whenBusy: "steer" }, root);
				arrived.resolve();
				await this.#follow(control, out, since, root);
			}, this.#background())
			.catch((error) => {
				arrived.reject(error);
				showWork(out, undefined, false);
			});
		return arrived.promise;
	}

	/** Waits for the agent's answer to what he brought, and says it. */
	async #follow(control: ControlOf, out: Out, since: number, root: Ctx<PiRoamPrincipal>): Promise<void> {
		// Steered into a run that is followed already: its one answer covers both.
		if (out.following !== undefined) return;
		const done = Promise.withResolvers<void>();
		out.following = done.promise;
		showWork(out, out.work ?? "think", false);
		let left = false;
		void out.body.ended.then(() => {
			left = true;
		});
		let isAnswered = false;
		try {
			for (let quiet = 0; !left && quiet < 15; ) {
				await sleep(LOOK_MS, root);
				const { state, answers } = await control.answer({}, root);
				if (state !== "idle") {
					quiet = 0;
					continue;
				}
				const answer = answers.at(-1);
				if (answer !== undefined && Number(answer.at) >= since) {
					const text = bubbleText(answer.text);
					// In a talk it was shown and read while it was written.
					if (text !== "" && out.conversation.mode !== "talk") {
						out.body.tell({ do: "show", mine: out.mine, text, thinks: false, open: true });
						out.speak(answer.text);
					}
					isAnswered = true;
					return;
				}
				quiet++;
			}
		} finally {
			out.following = undefined;
			done.resolve();
			showWork(out, undefined, isAnswered);
		}
	}

	/** Shows what the session's main conversation does until `context` ends, each thing long enough to be seen. */
	async #showWorks(agent: AgentOf, out: Out, context: Context): Promise<void> {
		// It has a value only while something follows it.
		const watch = await agent.conversations.watch(context);
		try {
			let changed = Promise.withResolvers<void>();
			watch.start(async () => changed.resolve());
			context.abortSignal?.addEventListener("abort", () => changed.resolve(), { once: true });
			while (context.abortSignal?.aborted !== true) {
				const main = agent.main.value;
				const run = agent.conversations.value.rows.find((row) => row.conversation === main)?.run;
				const work = workOf(run);
				if (work !== out.work) {
					// An answer he brought about is in his bubble before he is glad of it.
					if (work === undefined) await out.following;
					showWork(out, work, run?.kind === "idle");
					await sleep(SIGN_MS, context).catch(() => {});
				}
				await changed.promise;
				changed = Promise.withResolvers<void>();
			}
		} finally {
			void watch.stop();
		}
	}

	/** Shows what the session's subagents do as what he does on the side, until `context` ends. */
	async #showAsides(agent: AgentOf, out: Out, context: Context): Promise<void> {
		const watch = await agent.subagents.watch(context);
		try {
			let changed = Promise.withResolvers<void>();
			watch.start(async () => changed.resolve());
			context.abortSignal?.addEventListener("abort", () => changed.resolve(), { once: true });
			for (let shown: readonly Aside[] = []; context.abortSignal?.aborted !== true; ) {
				const { rows } = agent.subagents.value;
				const now = asidesOf(rows);
				const isSame =
					now.length === shown.length &&
					now.every(
						({ id, work, name }, at) =>
							shown[at]?.id === id && shown[at].work === work && shown[at].name === name,
					);
				if (!isSame) {
					const ends = shown
						.filter(({ id }) => !now.some((one) => one.id === id))
						.map(({ id }) => endOf(id, rows));
					const ended = ends.find((how) => how === "failed") ?? ends.find((how) => how === "done");
					out.body.tell({
						do: "aside",
						now: now.map(({ since, ...one }) => ({ ...one, seconds: Math.max(0, (Date.now() - since) / 1000) })),
						...(ended && { ended }),
					});
					shown = now;
					// Tools can be quicker than an eye.
					await sleep(SIGN_MS, context).catch(() => {});
				}
				await changed.promise;
				changed = Promise.withResolvers<void>();
			}
		} finally {
			void watch.stop();
		}
	}

	/** Somebody stopped something he does on the side: that one alone, and the agent hears of it. */
	async #stops(session: SessionId, conversation: string): Promise<void> {
		try {
			await this.#runtime().host.root(async (root) => {
				const control = await root.get(SessionControl, { session });
				await control.stop({ conversation: conversation as never }, root);
			}, this.#background());
		} catch (error) {
			reportWarning(
				`pixi: what he does on the side for ${session} was not stopped: ${whyOf(error)}`,
				this.#background(),
			);
		}
	}

	/** Has him remember in which folder his session works on each computer, until `context` ends. */
	async #remembers(creature: CreatureId, agent: AgentOf, context: Ctx<PiRoamPrincipal>): Promise<void> {
		const { worksIn } = await context.get(CreatureState, { creature });
		for (let last: { machine: string; folder: string } | null | undefined; ; ) {
			last = await until(agent.location, (now) => now !== undefined && now !== last, context);
			if (last) await worksIn({ machine: last.machine, folder: last.folder }, context);
		}
	}

	/** Writes where he is. */
	async #says(creature: CreatureId, where: Whereabouts, context: Context): Promise<void> {
		console.log(
			`[pixi where ${creature.slice(-8)}] ${where.kind}${where.machine && ` ${where.machine}`}${where.why && `: ${where.why}`}`,
		);
		await this.#runtime().host.root(
			async (root) => (await root.get(CreatureState, { creature })).setWhere({ where }, root),
			context,
		);
	}

	#context: Context | undefined;
	#background(): Context {
		if (this.#context === undefined) throw new Error("the keeper isn't running");
		return this.#context;
	}

	/** The context everything he brings runs in: it ends with the plugin. */
	set life(context: Context) {
		this.#context = context;
	}
}

/** Has him show `work`; none: the session is done, `isAnswered`: with an answer for him to be glad of. */
function showWork(out: Out, work: Work | undefined, isAnswered: boolean): void {
	if (work === out.work) return;
	out.work = work;
	out.body.tell(work === undefined ? { do: "busy", on: false, answered: isAnswered } : { do: "busy", on: true, work });
}

type ControlOf = Awaited<ReturnType<typeof controlOf>>;
type AgentOf = Awaited<ReturnType<typeof agentOf>>;
const agentOf = (session: SessionId, ctx: Ctx<PiRoamPrincipal>) =>
	ctx.get(AgentKind.contract, { workspace: session as unknown as WorkspaceId, thing: "" as never });
const controlOf = (session: SessionId, ctx: Ctx<PiRoamPrincipal>) => ctx.get(SessionControl, { session });

const whyOf = (error: unknown): string => (error instanceof Error ? error.message : String(error)).slice(0, 300);

/** Runs the server's keeper; answers how to reach it. */
export function serveKeeper(host: FacetHost<PiRoamPrincipal>, door: DoorNow): () => Keeper {
	let keeper: Keeper | undefined;
	contribute(host, pixiPlugin.id("keeper"), (self) => {
		const runtime = self.registry(ServerRuntime);
		const connections = self.registry(MachineConnections);
		self.onLive(async (ctx) => {
			keeper = new Keeper(
				door,
				() => runtime.value,
				() => connections.value,
			);
			keeper.life = ctx;
			await keeper.keep(ctx as Ctx<PiRoamPrincipal>);
		});
	});
	return () => {
		if (keeper === undefined) throw invalid("args", `${NAME}'s plugin is starting: try again`);
		return keeper;
	};
}
