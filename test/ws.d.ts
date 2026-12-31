// What the tests use of `ws`, which comes with Pi Roam without its types.
declare module "ws" {
	type Socket = {
		on(event: "message", heard: (data: Uint8Array, isBinary: boolean) => void): void;
		send(data: string | Uint8Array): void;
	};
	export class WebSocketServer {
		constructor(options: { readonly port: number; readonly host: string });
		readonly clients: ReadonlySet<Socket>;
		once(event: "listening", done: (value?: unknown) => void): void;
		on(event: "connection", made: (socket: Socket) => void): void;
		address(): unknown;
		close(): void;
	}
}
