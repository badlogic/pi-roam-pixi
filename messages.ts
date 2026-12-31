// The texts people read.

import { NAME } from "./name.ts";
import { pixiPlugin } from "./plugin.ts";

export const messages = pixiPlugin.messages({
	en: {
		kindTitle: NAME,
		view: NAME,
		tickRead: "See",
		tickEdit: "Let out, take in and dress",
		away: `${NAME} is in.`,
		coming: (machine: string) => (machine === "" ? "On his way…" : `On his way to ${machine}…`),
		here: (machine: string) => `He is on ${machine}'s desktop. Click him there to talk to this session.`,
		stuck: (why: string) => `He can't come out: ${why}`,
		letOut: "Let him out",
		takeIn: "Take him in",
		notASession: `${NAME} belongs in a session: make him there.`,
		// Why he can't come out.
		noMachine: "this session works on no machine",
		noDesktop: (machine: string) => `${machine} is neither a Mac nor a Windows PC`,
		unreachable: (machine: string) => `${machine} can't be reached`,
		notReleased: "this version of the plugin has no program for that system yet",
		// The tools' Settings.
		toolsTitle: `${NAME}'s tools`,
		toolsNote: `Agents speak, ask and act through ${NAME} on the desktop of the computer they work on.`,
		toolsHidden: `Disabled here: agents here and below can't use ${NAME}.`,
		toolCome: "Let him out",
		toolLeave: "Take him in",
		toolLook: "See where he is and which windows there are",
		toolSay: "Say something in his bubble",
		toolAsk: "Ask something there",
		toolGo: "Send him to a window",
		toolMood: "Show a mood",
	},
	de: {
		kindTitle: NAME,
		view: NAME,
		tickRead: "Sehen",
		tickEdit: "Herauslassen, hereinholen und anziehen",
		away: `${NAME} ist drinnen.`,
		coming: (machine: string) => (machine === "" ? "Er kommt gerade…" : `Er kommt gerade auf ${machine}…`),
		here: (machine: string) =>
			`Er ist auf dem Desktop von ${machine}. Klick ihn dort an, um mit dieser Sitzung zu reden.`,
		stuck: (why: string) => `Er kann nicht heraus: ${why}`,
		letOut: "Herauslassen",
		takeIn: "Hereinholen",
		notASession: `${NAME} gehört in eine Sitzung: Leg ihn dort an.`,
		noMachine: "diese Sitzung arbeitet auf keinem Rechner",
		noDesktop: (machine: string) => `${machine} ist weder ein Mac noch ein Windows-PC`,
		unreachable: (machine: string) => `${machine} ist nicht erreichbar`,
		notReleased: "diese Version des Plugins hat für dieses System noch kein Programm",
		toolsTitle: `${NAME}s Werkzeuge`,
		toolsNote: `Agenten sprechen, fragen und handeln durch ${NAME} auf dem Desktop des Rechners, auf dem sie arbeiten.`,
		toolsHidden: `Hier ausgeschaltet: Agenten hier und darunter können ${NAME} nicht benutzen.`,
		toolCome: "Ihn herauslassen",
		toolLeave: "Ihn hereinholen",
		toolLook: "Sehen, wo er ist und welche Fenster es gibt",
		toolSay: "In seiner Blase etwas sagen",
		toolAsk: "Dort etwas fragen",
		toolGo: "Ihn zu einem Fenster schicken",
		toolMood: "Eine Stimmung zeigen",
	},
});
