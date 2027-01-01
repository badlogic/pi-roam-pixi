// The stand-in's switch for what the agent is told while somebody talks with it, and its section, as the real plugin has them.

import { bool, defineFacet, method, nul, obj, opt, Session, SessionId, str } from "@earendil-works/pi-roam/v1";
import { ConversationKey } from "@earendil-works/pi-roam/v1/harness";
import { admitBySessionAccess, defineExtension, section } from "@earendil-works/pi-roam/v1/worker";
import { HarnessPlugins } from "@earendil-works/pi-roam/v1/worker/harness";
import { voicePlugin } from "./plugin.ts";

const VoiceMode = voicePlugin.remote("mode", {
	version: 1,
	params: { session: SessionId, conversation: ConversationKey },
	hostAddress: ({ session }) => Session({ session }),
	admission: obj({}),
	state: { on: bool() },
	methods: {
		set: method(
			obj({
				on: bool(),
				language: opt(str({ min: 2, max: 20, pattern: "^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8}){0,3}$" })),
			}),
			nul(),
		),
	},
	ticks: { read: { gives: ["on"] }, send: { gives: ["on", "set"] } },
});

const talked = new Set<string>();

export default defineFacet((host, self) => {
	self.contribute(HarnessPlugins, [
		defineExtension({
			name: voicePlugin.id("voice"),
			sections: [
				section("voice", ({ conversationId }) =>
					talked.has(String(conversationId)) ? "THE PERSON IS TALKING TO YOU BY VOICE." : undefined,
				),
			],
		}),
	]);
	host.serve(
		VoiceMode,
		({ conversation }, _principal, _admitted, own) => {
			const on = own.writable(false);
			own.open(
				async () => conversation,
				() => void talked.delete(conversation),
			);
			return {
				on: () => own.derive([on], ([value]) => value),
				set: async ({ on: next }) => {
					if (next) talked.add(conversation);
					else talked.delete(conversation);
					on.set(next);
					return null;
				},
			};
		},
		{ admit: admitBySessionAccess(VoiceMode) },
	);
});
