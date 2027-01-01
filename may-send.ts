// Whether the person whose creature he is may still send to the session's agent: a talk is theirs, and ends when they no longer may.

import {
	type Ctx,
	callerKeyOf,
	type PersonId,
	type PiRoamPrincipal,
	until,
	type WorkspaceId,
} from "@earendil-works/pi-roam/v1";
import { Gives } from "@earendil-works/pi-roam/v1/server";
import { AgentKind } from "@earendil-works/pi-roam/v1/sessions";

/** Resolves once `person`, who may send to the agent of the session `workspace`, no longer may; rejects when `ctx` ends first. */
export async function untilMayNot(workspace: WorkspaceId, person: PersonId, ctx: Ctx<PiRoamPrincipal>): Promise<void> {
	const { answers } = await ctx.get(Gives, { workspace, callerKey: callerKeyOf({ kind: "person", person }) });
	const may = (given: typeof answers.value | undefined) =>
		Object.values(given ?? {}).some(({ kind, ticks }) => kind === AgentKind.name && ticks.includes("send"));
	await until(answers, may, ctx);
	await until(answers, (given) => given !== undefined && !may(given), ctx);
}
