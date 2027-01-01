// His body while it runs: one process on the machine, started over the machine's own connection with plain pipes. Requests
// are answered by id, events go to a listener. When its input ends, it ends.

import { spawn } from "node:child_process";
import type { Context } from "@earendil-works/pi-roam/v1";
import { NodeExecutionEnv, openProcess, RemoteExecutionEnv } from "@earendil-works/pi-roam/v1/server";
import type { MachineHost } from "@earendil-works/pi-roam/v1/server/environments";
import { type BodyEvent, Decoder, encode, type Frame, KIND, PROTOCOL } from "./protocol.ts";

/** How long it may take to say hello, and to answer: going to a window takes him a few seconds. */
const HELLO_MS = 30_000;
const ANSWER_MS = 20_000;
/** How long it may take to end once its input did. */
const END_MS = 3_000;
/** The end of what it wrote to its log, for the reason it ended. */
const LOG_MAX = 1_000;

/** Why he refused a request. */
export class BodyRefused extends Error {
	readonly code: string;
	constructor({ code, message }: { readonly code: string; readonly message: string }) {
		super(message);
		this.code = code;
	}
}

type Pipes = { write(bytes: Uint8Array): void; closeInput(): void; kill(): void; readonly exited: Promise<unknown> };
type Waiting = { resolve(answer: Readonly<Record<string, unknown>>): void; reject(error: Error): void };

/** One running body. */
export class Body {
	readonly #waiting = new Map<number, Waiting>();
	readonly #hello = Promise.withResolvers<void>();
	readonly #ended = Promise.withResolvers<string>();
	readonly #tell: (event: BodyEvent) => void;
	readonly #hears: (samples: Uint8Array) => void;
	#pipes: Pipes | undefined;
	#last = 0;
	#log = "";
	#over = false;

	private constructor(tell: (event: BodyEvent) => void, hears: (samples: Uint8Array) => void) {
		this.#tell = tell;
		this.#hears = hears;
	}

	/** Starts the program at `path` on the machine behind `host`; `tell` hears what happens to him, `hears` gets what his microphone hears. */
	static async start(
		host: MachineHost,
		path: string,
		tell: (event: BodyEvent) => void,
		hears: (samples: Uint8Array) => void = () => {},
	): Promise<Body> {
		const body = new Body(tell, hears);
		body.#hello.promise.catch(() => {});
		const decoder = new Decoder((frame) => body.#take(frame));
		body.#pipes = await open(host, path, {
			onStdout: (bytes) => {
				try {
					if (!body.#over) decoder.push(bytes);
				} catch (error) {
					body.#end(`he broke his protocol: ${String(error)}`);
				}
			},
			onStderr: (bytes) => {
				body.#log = (body.#log + Buffer.from(bytes).toString()).slice(-LOG_MAX);
			},
		});
		const gone = (how: unknown) =>
			body.#end([`his program ended (${String(how)})`, body.#log.trim()].filter(Boolean).join(": "));
		// Without an end of its own the way to it is gone: his computer sleeps, or is off the net.
		body.#pipes.exited.then(gone, () => body.#end("the connection to his computer was lost"));
		const timer = setTimeout(() => body.#end("his program did not start in time"), HELLO_MS);
		try {
			await body.#hello.promise;
		} finally {
			clearTimeout(timer);
		}
		return body;
	}

	/** Resolves once he ended, to why. */
	get ended(): Promise<string> {
		return this.#ended.promise;
	}

	/** Asks him `request`; rejects with why he refused, or once he ended. */
	ask(request: object, context: Context): Promise<Readonly<Record<string, unknown>>> {
		if (this.#over) return Promise.reject(new Error("he just left: try again"));
		const id = ++this.#last;
		return new Promise((resolve, reject) => {
			const settled = (act: () => void) => {
				clearTimeout(timer);
				context.abortSignal?.removeEventListener("abort", aborted);
				this.#waiting.delete(id);
				act();
			};
			const aborted = () => settled(() => reject(context.abortSignal?.reason));
			const timer = setTimeout(() => settled(() => reject(new Error("he did not answer in time"))), ANSWER_MS);
			context.abortSignal?.addEventListener("abort", aborted, { once: true });
			this.#waiting.set(id, {
				resolve: (answer) => settled(() => resolve(answer)),
				reject: (error) => settled(() => reject(error)),
			});
			this.send(KIND.request, id, request);
		});
	}

	/** Tells him `request`; nobody waits for how it goes. */
	tell(request: object): void {
		this.send(KIND.request, ++this.#last, request);
	}

	/** Sends a frame; dropped once he ended. */
	send(kind: number, id: number, body: object | Uint8Array): void {
		if (!this.#over) this.#pipes?.write(encode(kind, id, body));
	}

	/** Takes him away. */
	close(): void {
		this.#end("he was hidden");
	}

	#take({ kind, id, body }: Frame): void {
		switch (kind) {
			case KIND.hello: {
				const { protocol } = body as { protocol: number };
				if (protocol === PROTOCOL) this.#hello.resolve();
				else this.#end(`his program speaks protocol ${protocol}, this plugin ${PROTOCOL}`);
				return;
			}
			case KIND.answer:
				this.#waiting.get(id)?.resolve(body as Readonly<Record<string, unknown>>);
				return;
			case KIND.failure:
				this.#waiting.get(id)?.reject(new BodyRefused(body as { code: string; message: string }));
				return;
			case KIND.heard:
				this.#hears(body as Uint8Array);
				return;
			case KIND.event:
				this.#tell(body as BodyEvent);
				return;
		}
	}

	#end(why: string): void {
		if (this.#over) return;
		this.#over = true;
		this.#ended.resolve(why);
		const error = new Error(why);
		this.#hello.reject(error);
		for (const waiting of [...this.#waiting.values()]) waiting.reject(error);
		const pipes = this.#pipes;
		if (pipes === undefined) return;
		pipes.closeInput();
		const timer = setTimeout(() => pipes.kill(), END_MS);
		timer.unref();
		const over = () => clearTimeout(timer);
		pipes.exited.then(over, over);
	}
}

type Output = { readonly onStdout: (bytes: Uint8Array) => void; readonly onStderr: (bytes: Uint8Array) => void };

/** Starts the program at `path`: through the machine's pi-env connection, or here where the server runs on it. */
async function open(host: MachineHost, path: string, output: Output): Promise<Pipes> {
	const { env } = host;
	if (env instanceof RemoteExecutionEnv) {
		const remote = await openProcess(env.connection, { cwd: host.home, argv: [path], ...output });
		return {
			write: (bytes) => remote.write(bytes),
			closeInput: () => remote.closeStdin(),
			kill: () => remote.close(),
			exited: remote.exited,
		};
	}
	if (!(env instanceof NodeExecutionEnv)) throw new Error("this kind of machine can't run a program with a desktop");
	const child = spawn(path, { cwd: host.home, stdio: "pipe" });
	child.stdout.on("data", output.onStdout);
	child.stderr.on("data", output.onStderr);
	// A write after its end: `exited` says so.
	child.stdin.on("error", () => {});
	const exited = new Promise((resolve) => {
		child.once("close", (code, signal) => resolve(signal ?? code));
	});
	await new Promise<void>((resolve, reject) => {
		child.once("error", reject);
		child.once("spawn", resolve);
	});
	return {
		write: (bytes) => void child.stdin.write(bytes),
		closeInput: () => void child.stdin.end(),
		kill: () => void child.kill("SIGKILL"),
		exited,
	};
}
