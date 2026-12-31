// The two steps of a session with a Pixi in it, for people and agents alike: an ordinary session, then him. Pi makes both in one
// commit only for its own kinds, so a session he can't be put into is taken away again.

/** Makes both: `session` first, then `pixi` in it. When he fails the session goes (`remove`), and why he failed is thrown. */
export async function madeTogether<S, P>(steps: {
	readonly session: () => Promise<S>;
	readonly pixi: (session: S) => Promise<P>;
	readonly remove: (session: S) => Promise<unknown>;
}): Promise<{ readonly session: S; readonly pixi: P }> {
	const session = await steps.session();
	try {
		return { session, pixi: await steps.pixi(session) };
	} catch (error) {
		const why = error instanceof Error ? error.message : String(error);
		await steps.remove(session).catch(() => {
			throw new Error(`${why} (An empty session was left behind and may not be removed by you.)`, { cause: error });
		});
		throw error;
	}
}
