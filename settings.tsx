// His settings: whether he is out, how large he is, how much he says by himself. How he looks and talks is no setting: that is
// his view's and the chat's.

import { Input, SegmentedControl, Stack, Text } from "@earendil-works/elanor-react";
import {
	CheckRow,
	ErrorLine,
	RowList,
	type ThingSettingsProps,
	useAction,
	useMessages,
} from "@earendil-works/pi-roam/v1/web";
import type { CreatureKind, Talk } from "./contract.ts";
import { messages } from "./messages.ts";

/** What they read. */
export const SETTINGS_READS = ["out", "size", "talk", "key"] as const;

const SIZES = { small: 0.7, middle: 1, large: 1.5, huge: 2 } as const;
const SIZE_NAMES = Object.keys(SIZES) as (keyof typeof SIZES)[];
const TALKS: readonly Talk[] = ["quiet", "normal", "chatty"];

export function PixiSettings({ held, readOnly }: ThingSettingsProps<typeof CreatureKind, typeof SETTINGS_READS>) {
	const { t } = useMessages(messages);
	const action = useAction(held);
	const { out, size, talk, key } = held.data;
	const edit = readOnly ? undefined : held.can.edit;
	return (
		<Stack gap="medium">
			<RowList>
				<CheckRow
					checked={out}
					disabled={edit === undefined}
					label={t("isOut")}
					onChange={(next) => action.run((ctx) => edit!.setOut({ out: next }, ctx))}
				/>
			</RowList>
			<Choice
				label={t("size")}
				names={SIZE_NAMES}
				say={(name) => t(name)}
				onChoose={edit && ((name) => action.run((ctx) => edit.setUp({ size: SIZES[name] }, ctx)))}
				// An agent may have set one in between.
				value={SIZE_NAMES.find((name) => SIZES[name] === size)}
			/>
			<Choice
				label={t("talk")}
				names={TALKS}
				say={(name) => t(name)}
				onChoose={edit && ((name) => action.run((ctx) => edit.setUp({ talk: name }, ctx)))}
				value={talk}
			/>
			<Stack gap="xSmall">
				<Text>{t("key")}</Text>
				<Input
					aria-label={t("key")}
					data-pixi-key=""
					disabled={edit === undefined}
					maxLength={1}
					onValueChange={(next) => {
						const letter = next.toUpperCase();
						if (/^[A-Z]$/.test(letter)) void action.run((ctx) => edit!.setKey({ key: letter }, ctx));
					}}
					onFocus={(event) => event.currentTarget.select()}
					value={key}
				/>
				<Text>{t("keyNote")}</Text>
			</Stack>
			<ErrorLine text={action.error} />
		</Stack>
	);
}

function Choice<N extends string>({
	label,
	names,
	say,
	value,
	onChoose,
}: {
	readonly label: string;
	readonly names: readonly N[];
	readonly say: (name: N) => string;
	readonly value: N | undefined;
	readonly onChoose: ((name: N) => void) | undefined;
}) {
	return (
		<Stack gap="xSmall">
			<Text>{label}</Text>
			<SegmentedControl.Root
				aria-label={label}
				disabled={onChoose === undefined}
				onValueChange={([next]) => next !== undefined && onChoose?.(next as N)}
				value={value === undefined ? [] : [value]}
			>
				{names.map((name) => (
					<SegmentedControl.Item data-pixi-set={name} key={name} value={name}>
						{say(name)}
					</SegmentedControl.Item>
				))}
			</SegmentedControl.Root>
		</Stack>
	);
}
