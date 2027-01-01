// A window's elements, as the computer use plugin reads them, in the few lines an agent needs to have an opinion of it: what matters
// most first chosen, then written in the order one reads it. Never more than `OUTLINE_MAX` characters, and what is left out is said.

/** An element as the computer use plugin's `tree` answers it, as far as it is looked at here. */
export type Seen = {
	readonly role: string;
	/** Left, top, width and height in the window. */
	readonly at: readonly number[];
	readonly label?: string;
	readonly value?: string;
	/** How long the value is where only its beginning came. */
	readonly valueLength?: number;
	/** Of a long text, from Computer use 0.6 on: the part in view and where it begins; else its end; else that nobody knows. */
	readonly inView?: string;
	readonly inViewFrom?: number;
	readonly end?: string;
	readonly inViewUnknown?: boolean;
	/** What is selected in it. */
	readonly selected?: string;
	readonly selectedLength?: number;
	readonly states?: readonly string[];
};

/** An outline, and how much it holds. */
export type Outline = {
	readonly text: string;
	/** Lines there was no room for. */
	readonly left: number;
	/** What it shows is next to nothing: a game, a video, a canvas. */
	readonly isSparse: boolean;
	/** A long text came without the part that is in view. */
	readonly isElsewhere: boolean;
};

/** About 1,500 tokens. */
export const OUTLINE_MAX = 5_200;
/** The most of one text, of the part of a long one that is in view, and of what is selected. */
const LINE_MAX = 700;
const VIEW_MAX = 2_000;
const SELECTED_MAX = 1_000;
/** With fewer letters than that a window said next to nothing. */
const SPARSE = 60;

/** What only holds others, or says nothing. */
const SILENT = new Set([
	"Window",
	"Group",
	"SplitGroup",
	"ScrollArea",
	"ScrollBar",
	"Splitter",
	"Toolbar",
	"WebArea",
	"Unknown",
	"Row",
	"Column",
	"Table",
	"List",
	"Outline",
	"TabGroup",
	"GrowArea",
	"Application",
	"ValueIndicator",
]);
const TEXTS = new Set(["StaticText", "Heading", "TextArea", "Cell"]);
const FIELDS = new Set(["TextField", "TextArea", "ComboBox", "SearchField"]);
const DIALOGS = new Set(["Sheet", "Dialog", "AlertDialog"]);
const WRONG =
	/\b(error|failed|failure|fatal|exception|traceback|warning|denied|refused|not found|unable|cannot|can't|invalid|fehler|fehlgeschlagen|warnung|ungültig|verweigert)\b/i;

const NAMES: Readonly<Record<string, string>> = {
	Heading: "heading",
	Button: "button",
	Link: "link",
	PopUpButton: "menu",
	MenuButton: "menu",
	MenuBarItem: "menu",
	MenuItem: "menu item",
	CheckBox: "checkbox",
	RadioButton: "option",
	Tab: "tab",
	Image: "picture",
	TextField: "field",
	SearchField: "field",
	ComboBox: "field",
	TextArea: "text",
	Slider: "slider",
	Switch: "switch",
};

type Line = {
	readonly text: string;
	readonly x: number;
	readonly y: number;
	readonly score: number;
	readonly letters: number;
};

/** The outline of `elements`; `near`: where in the window he was put. */
export function outlineOf(elements: readonly Seen[], near: readonly [number, number]): Outline {
	const size = elements.find(({ role }) => role === "Window")?.at ?? [0, 0, 1000, 1000];
	const far = Math.hypot(size[2]!, size[3]!) || 1;
	const dialogs = elements.filter(({ role }) => DIALOGS.has(role)).map(({ at }) => at);
	let isElsewhere = false;
	const lines: Line[] = [];
	const texts = elements.filter(({ role }) => role === "StaticText");
	for (const element of elements) {
		const said = wordsOf(element);
		// A cell often says again what the text in it says.
		if (said === undefined || (element.role === "Cell" && texts.some((text) => isInside(text, element)))) continue;
		const { role, at, states = [], valueLength, value = "" } = element;
		const [x = 0, y = 0, width = 0, height = 0] = at;
		// Far longer than what came, and begun above the window: what is in view is another part of it.
		const isCut = valueLength !== undefined && valueLength > value.length;
		// Before 0.6 it is only to be guessed.
		const isKnown = element.inView !== undefined || element.end !== undefined;
		if (isCut && !isKnown && (element.inViewUnknown === true || y < -20)) isElsewhere = true;
		const middle = [clamp(near[0], x, x + width), clamp(near[1], y, y + height)] as const;
		const isIn = dialogs.some(
			([dx = 0, dy = 0, dw = 0, dh = 0]) =>
				x >= dx - 1 && y >= dy - 1 && x + width <= dx + dw + 1 && y + height <= dy + dh + 1,
		);
		const score =
			(WRONG.test(said) ? 60 : 0) +
			(element.selected ? 70 : 0) +
			(isIn ? 50 : 0) +
			(states.includes("focused") || (states.includes("selected") && role !== "RadioButton" && role !== "Tab")
				? 25
				: 0) +
			(TEXTS.has(role) ? 40 : FIELDS.has(role) ? 35 : role === "Link" ? 15 : role === "Button" ? 12 : 5) -
			30 * Math.min(Math.hypot(near[0] - middle[0], near[1] - middle[1]) / far, 1);
		lines.push({
			text: said,
			x,
			y,
			score,
			letters: TEXTS.has(role) || element.selected || element.inView || element.end ? said.length : 0,
		});
	}
	const rows = joined(lines);
	let room = OUTLINE_MAX;
	const kept = rows
		.toSorted((a, b) => b.score - a.score)
		.filter(({ text }) => {
			if (text.length + 1 > room) return false;
			room -= text.length + 1;
			return true;
		});
	return {
		text: kept
			.toSorted((a, b) => a.y - b.y || a.x - b.x)
			.map(({ text }) => text)
			.join("\n"),
		left: rows.length - kept.length,
		isSparse: lines.reduce((sum, { letters }) => sum + letters, 0) < SPARSE,
		isElsewhere,
	};
}

/** What an element says; nothing of one that only holds others. */
function wordsOf(element: Seen): string | undefined {
	const { role, label = "", states = [], selected = "" } = element;
	const name = NAMES[role];
	if (states.includes("password")) return `${name ?? role} "${short(label, 80)}" (a password: not read)`;
	const said = ownWordsOf(element);
	const chosen = tidy(selected);
	if (chosen === "") return said;
	// What somebody selected is what they have in mind.
	const marked = `selected here: "${short(chosen, SELECTED_MAX)}"`;
	return said === undefined ? marked : `${said}\n${marked}`;
}

function ownWordsOf({ role, label = "", value = "", states = [], ...element }: Seen): string | undefined {
	if (SILENT.has(role)) return undefined;
	const name = NAMES[role];
	const marks = states.filter((state) => state === "focused" || state === "selected" || state === "disabled");
	const mark = marks.length > 0 ? ` (${marks.join(", ")})` : "";
	const { valueLength, inView, inViewFrom, end } = element;
	const whole = valueLength === undefined ? "" : ` of ${valueLength} characters`;
	if (inView !== undefined) {
		const from = inViewFrom === undefined || whole === "" ? "" : `, from ${inViewFrom}${whole}`;
		return `text${mark} (the part in view${from}): ${short(tidy(inView), VIEW_MAX)}`;
	}
	if (end !== undefined) return `text${mark} (its end${whole}): ${short(tidy(end), VIEW_MAX)}`;
	const more = valueLength !== undefined && valueLength > value.length ? ` … (the beginning${whole})` : "";
	const text = tidy(value);
	if (role === "StaticText" || role === "Cell")
		return text === "" && label === "" ? undefined : short(text || tidy(label), LINE_MAX) + more;
	if (role === "TextArea") return text === "" ? undefined : `text${mark}: ${short(text, LINE_MAX)}${more}`;
	if (label === "" && text === "") return undefined;
	const has = text !== "" && text !== label && !/^[\d.]+$/.test(text) ? `: ${short(text, 300)}${more}` : "";
	return `${name ?? role.toLowerCase()} "${short(tidy(label), 160)}"${mark}${has}`;
}

/** What stands beside each other on one line, as in a table, is one line here, too. */
function joined(lines: readonly Line[]): Line[] {
	const out: Line[] = [];
	for (const line of lines.toSorted((a, b) => a.y - b.y || a.x - b.x)) {
		const last = out.at(-1);
		const isBeside =
			last !== undefined &&
			Math.abs(last.y - line.y) < 4 &&
			line.letters > 0 &&
			last.letters > 0 &&
			!line.text.includes("\n") &&
			last.text.length + line.text.length < 200;
		if (isBeside)
			out[out.length - 1] = {
				...last,
				text: `${last.text} | ${line.text}`,
				score: Math.max(last.score, line.score),
				letters: last.letters + line.letters,
			};
		// A button's picture says what the button does.
		else if (last?.text !== line.text) out.push(line);
	}
	return out;
}

const isInside = ({ at: [x = 0, y = 0] }: Seen, { at: [left = 0, top = 0, width = 0, height = 0] }: Seen): boolean =>
	x >= left && y >= top && x <= left + width && y <= top + height;
const clamp = (value: number, from: number, to: number): number => Math.min(Math.max(value, from), to);
const tidy = (text: string): string =>
	text
		.replace(/[\t ]+/g, " ")
		.replace(/\n\s*\n+/g, "\n")
		.trim();
const short = (text: string, most: number): string => (text.length <= most ? text : `${text.slice(0, most)}…`);
