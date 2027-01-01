// Why he can't talk here, in a short line on his page, and for whoever may change it the way there: the Speech service's settings, or
// Plugins where the Voice mode plugin itself is what is missing.

import { Link } from "@earendil-works/elanor-react";
import { PI_WORKSPACE, type WorkspaceId } from "@earendil-works/pi-roam/v1";
import { homePath, useLinkHref, useLinks, useMessages, useThings, useWorkspace } from "@earendil-works/pi-roam/v1/web";
import { PluginsApp } from "@earendil-works/pi-roam/v1/web/chrome";
import type { VoiceState } from "./contract.ts";
import { messages } from "./messages.ts";
import styles from "./pixi.module.css";

/** The Voice mode plugin's kind, of which only the name is needed. */
const SPEECH = { kind: { kind: "badlogic.voice.speech" }, name: "badlogic.voice.speech" } as unknown as NonNullable<
	NonNullable<Parameters<typeof useThings>[1]>["kind"]
>;

export function SpeechNote(props: { readonly state: Exclude<VoiceState, "ready">; readonly workspace: WorkspaceId }) {
	const { t } = useMessages(messages);
	const { state, workspace } = props;
	return (
		<p className={styles.hint} data-pixi-voice={state}>
			{t(state)} {state === "unset" && <SetUp workspace={workspace} />}
			{state === "missing" && <Plugins />}
		</p>
	);
}

/** To the Speech service that counts here, for who may manage it. */
function SetUp({ workspace }: { readonly workspace: WorkspaceId }) {
	const { t } = useMessages(messages);
	const links = useLinks();
	const all = useThings(workspace, { kind: SPEECH });
	// The nearest is the last.
	const service = all.kind === "ready" ? all.rows.at(-1) : undefined;
	if (service === undefined || !service.ticks.includes("manage")) return null;
	const at = { kind: "thing", workspace: service.from ?? workspace, thing: service.thing } as const;
	return <Link href={links.href(at, { kind: "settings" })}>{t("setUpSpeech")}</Link>;
}

/** To Pi's plugins, for who may change what is in Global. */
function Plugins() {
	const { t } = useMessages(messages);
	const href = useLinkHref();
	const pi = useWorkspace(PI_WORKSPACE, []);
	if (pi.kind !== "ready" || pi.held.can.share === undefined) return null;
	return <Link href={href(homePath([], PluginsApp))}>{t("openPlugins")}</Link>;
}
