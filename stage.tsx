// Him on a page, alive: he looks after the pointer, blinks, shows a mood, waves when he is clicked. And small still pictures of
// him for what one may choose. Both are the program's own drawing.

import { usePaneShown } from "@earendil-works/pi-roam/v1/web/layout";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import type { Drawing, Pose } from "./drawing.ts";
import type { LookData } from "./looks.ts";
import { pageDrawing } from "./page-drawing.ts";
import styles from "./pixi.module.css";

/** How long a pose is held, as on the desktop. */
const POSE_MS = 1000 / 12;
/** Left alone so long he holds still, but for a blink. */
const RESTS_MS = 20_000;
/** The most pixels each way: more is not seen and costs a phone. */
const SIDE_MAX = 640;

/** The moods a press goes through, and how long one is shown. */
const MOODS = ["happy", "love", "surprised", "think", "sad", "angry", "sleepy", "sleep", "held"] as const;
const MOOD_MS = 6000;

/** Him in `look`; pressed, he shows another mood. `label` for those who can't see him. */
export function Stage(props: {
	readonly look: LookData;
	readonly label: string;
	readonly say: (mood: (typeof MOODS)[number]) => string;
	/** What he does while nobody asks for a mood. */
	readonly does: Pose;
}) {
	const { look, label, say, does } = props;
	const [mood, setMood] = useState<number>();
	const turn = useRef(-1);
	const pose: Pose = mood === undefined ? does : MOODS[mood]!;
	useEffect(() => {
		if (mood === undefined) return;
		const timer = setTimeout(() => setMood(undefined), MOOD_MS);
		return () => clearTimeout(timer);
	}, [mood]);
	const canvas = useRef<HTMLCanvasElement>(null);
	const [drawing, setDrawing] = useState<Drawing>();
	const isShown = usePaneShown();
	const now = useRef({
		x: 0,
		y: 0,
		to: [0, 0],
		wakesUntil: 0,
		blinkAt: 0,
		fresh: true,
		isDressed: false,
	});
	useEffect(() => {
		let left = false;
		pageDrawing().then(
			(made) => {
				if (!left) setDrawing(made);
			},
			(error) => console.warn("pixi:", error),
		);
		return () => {
			left = true;
		};
	}, []);
	useEffect(() => {
		if (drawing === undefined) return;
		now.current.isDressed = drawing.wear(look, true) === undefined;
		now.current.fresh = true;
		now.current.wakesUntil = performance.now() + RESTS_MS;
	}, [drawing, look]);
	// biome-ignore lint/correctness/useExhaustiveDependencies: a new pose wakes him
	useEffect(() => {
		now.current.wakesUntil = performance.now() + RESTS_MS;
	}, [pose]);
	const step = useEffectEvent((time: number) => {
		const [element, him] = [canvas.current, now.current];
		// The timer may come before his first look is on.
		if (element === null || drawing === undefined || !him.isDressed || document.hidden) return;
		const blinks = time - him.blinkAt;
		if (blinks > 200) him.blinkAt = time + 2500 + Math.random() * 3500;
		const isBlinking = blinks > 0;
		if (time > him.wakesUntil && !isBlinking && !him.fresh) return;
		him.x += (him.to[0]! - him.x) * 0.45;
		him.y += (him.to[1]! - him.y) * 0.45;
		const isStill = matchMedia("(prefers-reduced-motion: reduce)").matches;
		const side = Math.min(Math.round(element.clientWidth * devicePixelRatio), SIDE_MAX);
		if (side === 0) return;
		const moment = {
			pose,
			t: isStill ? 0.45 : time / 1000,
			look: [him.x, him.y] as const,
			blink: isBlinking && !isStill ? 1 : 0,
		};
		const pixels = drawing.draw(moment, side, !him.fresh && !isStill);
		him.fresh = false;
		if (element.width !== side) element.width = element.height = side;
		element.getContext("2d")?.putImageData(new ImageData(pixels, side, side), 0, 0);
		element.dataset.pixiDrawn = pose;
	});
	useEffect(() => {
		if (!isShown) return;
		const timer = setInterval(() => step(performance.now()), POSE_MS);
		const follow = (event: PointerEvent) => {
			const box = canvas.current?.getBoundingClientRect();
			if (box === undefined) return;
			const aim = (at: number, from: number, long: number) =>
				Math.max(-1, Math.min(1, (at - from - long / 2) / Math.max(long, 1)));
			now.current.to = [aim(event.clientX, box.x, box.width), aim(event.clientY, box.y, box.height)];
			now.current.wakesUntil = performance.now() + RESTS_MS;
		};
		window.addEventListener("pointermove", follow);
		return () => {
			clearInterval(timer);
			window.removeEventListener("pointermove", follow);
		};
	}, [isShown]);
	return (
		<button
			aria-label={label}
			className={styles.stage}
			data-pixi-stage-press=""
			onClick={() => {
				turn.current = (turn.current + 1) % MOODS.length;
				setMood(turn.current);
			}}
			type="button"
		>
			<canvas aria-hidden="true" className={styles.picture} data-pixi-stage="" ref={canvas} />
			<span aria-live="polite" className={styles.mood}>
				{mood === undefined ? "" : say(MOODS[mood]!)}
			</span>
		</button>
	);
}

/** Pixels each way of a small picture. */
const SMALL = 208;

/** Small pictures are made one after the other, so the page stays quick, and kept while it lives. */
const pictures = new Map<string, ImageData>();
let line: Promise<Drawing> | undefined;

function picture(look: LookData): Promise<ImageData> {
	const key = JSON.stringify(look);
	line ??= pageDrawing();
	const made = line.then(async (drawing) => {
		const known = pictures.get(key);
		if (known !== undefined) return known;
		await new Promise((resolve) => setTimeout(resolve));
		drawing.wear(look, true);
		const image = new ImageData(drawing.draw({ pose: "calm", t: 0.45 }, SMALL).slice(), SMALL, SMALL);
		if (pictures.size > 200) pictures.clear();
		pictures.set(key, image);
		return image;
	});
	line = Promise.all([line, made.catch(() => undefined)]).then(([drawing]) => drawing);
	line.catch(() => {
		line = undefined;
	});
	return made;
}

/** A small still picture of him in `look`. */
export function Portrait({ look }: { readonly look: LookData }) {
	const canvas = useRef<HTMLCanvasElement>(null);
	useEffect(() => {
		let left = false;
		picture(look).then(
			(image) => {
				if (!left) canvas.current?.getContext("2d")?.putImageData(image, 0, 0);
			},
			(error) => console.warn("pixi:", error),
		);
		return () => {
			left = true;
		};
	}, [look]);
	return <canvas className={styles.portrait} height={SMALL} ref={canvas} width={SMALL} />;
}
