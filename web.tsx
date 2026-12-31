// The plugin on the page: the creature's view (where he is, let out, take in), his tools' switches, and the texts.

import { Button, Stack, Text } from "@earendil-works/elanor-react";
import { defineFacet, Translations } from "@earendil-works/pi-roam/v1";
import {
	CheckRow,
	ErrorLine,
	SmartToyIcon,
	type ThingViewProps,
	thingPage,
	useAction,
	useMessages,
} from "@earendil-works/pi-roam/v1/web";
import { switchesPage } from "@earendil-works/pi-roam/v1/web/harness";
import { CreatureKind, CreatureView, LookKind, LookView, PIXI_SWITCHES, PixiToolsKind } from "./contract.ts";
import { messages } from "./messages.ts";

export default defineFacet((_host, self) => {
	thingPage(self, CreatureKind, {
		title: messages.message("kindTitle"),
		icon: SmartToyIcon,
		views: [
			{
				id: CreatureView,
				title: messages.message("view"),
				area: "main",
				component: Creature,
				read: ["out", "where"],
			},
		],
	});
	thingPage(self, LookKind, {
		title: messages.message("lookTitle"),
		icon: SmartToyIcon,
		views: [{ id: LookView, title: messages.message("lookTitle"), area: "main", component: Looks, read: ["wears"] }],
	});
	switchesPage(self, PixiToolsKind, {
		makeRow: CheckRow,
		title: messages.message("toolsTitle"),
		icon: SmartToyIcon,
		switches: PIXI_SWITCHES,
		note: messages.message("toolsNote"),
		hiddenLine: messages.message("toolsHidden"),
		labels: {
			come: { label: messages.message("toolCome") },
			leave: { label: messages.message("toolLeave") },
			look: { label: messages.message("toolLook") },
			say: { label: messages.message("toolSay") },
			ask: { label: messages.message("toolAsk") },
			go: { label: messages.message("toolGo") },
			mood: { label: messages.message("toolMood") },
		},
	});
	self.contribute(Translations, messages.translations);
});

/** How he looks. */
function Looks({ held }: ThingViewProps<typeof LookKind, ["wears"]>) {
	return <Text data-pixi-look={held.data.wears}>{held.data.wears}</Text>;
}

/** Where he is, and the way out or in for those who may. */
function Creature({ held }: ThingViewProps<typeof CreatureKind, ["out", "where"]>) {
	const { out, where } = held.data;
	const { t } = useMessages(messages);
	const action = useAction(held);
	const edit = held.can.edit;
	const line = !out
		? t("away")
		: where.kind === "here"
			? t("here", where.machine)
			: where.kind === "stuck"
				? t("stuck", where.why)
				: t("coming", where.machine);
	return (
		<Stack gap="small">
			<Text data-pixi-where={out ? where.kind : "away"}>{line}</Text>
			{edit !== undefined && (
				<Button
					data-pixi-out={!out}
					pending={action.pending}
					onClick={() => action.run((ctx) => edit.setOut({ out: !out }, ctx))}
				>
					{out ? t("takeIn") : t("letOut")}
				</Button>
			)}
			<ErrorLine text={action.error} />
		</Stack>
	);
}
