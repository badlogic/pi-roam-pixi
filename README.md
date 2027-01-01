# Pixi

Pixi is a small clay creature on the desktop of the Mac or Windows PC a session works on. Click him and write, and the
session's agent answers in his speech bubble. Set him down on a window and the agent has a look at it. The agent speaks,
asks and goes to windows through him.

An experiment, not released: there is no program to download yet. He comes in eleven looks, from Buddy to Drama, and
the agent makes any other: ask for a dog or a pirate.

## Use

**New Pixi session**, in the ⋯ beside New, in New's sheet, in the menu of a project and in the command menu (⌘K), makes a session
with him in it. Where new sessions work on a computer without a desktop, it takes the one Mac or Windows PC there is, or asks which. He comes
to the desktop of the Mac or Windows PC it works on by himself and follows it to another. Archived, he goes; restored, he
comes back. Any other session gets one with **+**, New…, or when the agent is asked to show him.

Beside the chat you see him alive. Press him for his moods, put on one of the ready looks or one you saved, and ask for everything else: a
hat, Monday's eyes, other colours, a dog, your grandma. On a phone you ask right there, and he answers above his head. The line under him says
which computer he is on. Choose another there, and the session moves with him, into the folder it last had on it. There one hides and shows him,
too, and restarts him when he can't be found.

**How he talks** is a text of his own, his personality: read it, change it as you like, or tell him ("be meaner", "no jokes"). He comes snarky.
It stays with him whatever he looks like; the text before and the one he came with are a step away.

- **Click** him: his bubble opens. Return sends, Shift+Return makes a line, Escape or another click closes it.
- **Set him down on a window** and he looks at it: he reads what it shows and says in a sentence or two what he makes of it.
- **Throw** him.
- Left alone he strolls, sits on your windows and falls asleep. He hides while an app fills the screen.

**He speaks**, if you ask him to or turn it on in his settings: what stands in his bubble he also says, in the voice of the Speech service of this Pi (the
[Voice mode plugin](https://github.com/badlogic/pi-roam-voice), 0.4.0 or newer; without it he only writes). He reads no code and no
addresses. The light in his bubble stops him, as does writing to him or locking the screen; while another program on a Mac uses the microphone he says nothing.

**Talk with him, or dictate**: click him, and his bubble opens with the same field and buttons as Pi's own composer. The wave turns on
talking with each other: speak, and he answers aloud, sentence by sentence while the answer is written. Talk over him and he stops and
listens; say "stop" and the work stops, too. The microphone with lines turns on dictation: what you say goes into the field, Return sends
it. While one is on, a coloured light stands in its place, which ends it (while he speaks, it only stops that), and beside it your
microphone and his voice can be muted.

A click on him only opens and closes the bubble. Closed, talking and dictating go on, and a small light at him shows it, with what is
muted beside it. Control+Option+Command+M on a Mac, Ctrl+Alt+Shift+M on Windows, mutes your microphone meanwhile; another letter is in his
settings. Both are off until somebody turns them on, also after a restart, and go on while he is out of sight: on another desktop, or under an app that
fills the screen. They end when the screen is locked, the computer sleeps, or his session moves to another one. Voice
mode and dictation in Pi's page go first: when one is turned on in the same session he stops and says so.

**What he reads of a window** comes through the [computer use plugin](https://github.com/badlogic/pi-roam-computer-use), if this session's
agents have its tools: the window's text and controls, as a screen reader gets them, at most some 1,500 tokens, what matters first. No
picture; only of a window that says next to nothing of itself the agent may take a small one. Password managers, private windows of browsers
and password fields are never read; more programs can be named in his settings, and the switch there turns all of it off. Nothing is
clicked or changed. Without that plugin he knows the program and the title.

**What takes longer** he does on the side, and can be talked to meanwhile: his bubble lists it, with a cross beside each to stop it, and
one sees it in his hand: a book, a pad, a screen. Hanging under a window that fills the screen he holds on with the other one. (In the chat
one sees how: these are subagents.)

The first time, macOS asks whether Pixi may use the microphone. For the rest he needs no permission. Work inside apps is the
computer use plugin's, too.

## What it means for a computer

He goes where the session's agents may work already, and leaves when they may no longer. Whoever sits at that computer can
write to the agent through him, as if they sat in the session: their messages are marked as Pixi's, not as a person's.
The agent can list the names and titles of the windows there.

While a conversation is on, what the microphone of that computer hears goes to the Speech service of this Pi, which turns it into words;
the words become messages of the session. Muted or off, the microphone is closed at the system. The sound is not kept, and the program on
the computer gets no address and no token.

## How it works

The plugin starts one small program on the machine, over the machine's own connection, and talks to it over its standard
input and output ([docs/protocol.md](docs/protocol.md)). It opens no port and keeps no secret. When the connection ends, so
does he.

| | |
| --- | --- |
| `keeper.ts` | keeps every creature that is out on its session's machine; what happens to him becomes a message, the answer goes into his bubble |
| `body-process.ts`, `systems.ts`, `body-file.ts` | the program: started, put on the machine, checked |
| `tools.ts`, `picture.ts` | the agents' tools: him on the desktop, how he looks, and a session with one of his own |
| `drawing.wasm`, `drawing.ts` | the program's own drawing for Pi's server and pages, built from `body/wasm` with `npm run drawing` |
| `saved.ts` | the looks a person saved |
| `voice.ts`, `voice-door.ts`, `room.ts` | what he says aloud, through the Voice mode plugin |
| `conversation.ts`, `talk.ts`, `dictation.ts` | talking and dictating: when they are on, and who speaks when |
| `voice-mode.ts` | has the agent speak as in Pi's voice mode while it is talked with, with that plugin's own instructions |
| `may-send.ts` | ends a talk when its person may no longer write to the session |
| `look-at.ts`, `outline.ts`, `eyes.ts`, `computer-door.ts` | a window he is set down on: read, made short, told |
| `record.ts` | where the time went before he answered, a line in the server's log |
| `voice/` | the Voice mode plugin's own rules for that, taken over: what is read aloud, what interrupts, what waits |
| `ears/` | Pixi.app: his microphone on a Mac |
| `work.ts` | what he shows of the session's work, and what its subagents do as what he does on the side |
| `pixi-view.tsx`, `stage.tsx` | his page: him alive, with what he says above him |
| `place.tsx`, `shelf.tsx`, `manner.tsx` | on it: where he is, the looks there are, how he talks |
| `chat.ts`, `ask.tsx` | asking him there, on a phone: Pi's own message field, and his answer |
| `new-session.tsx`, `desktop-choice.ts`, `desktops.ts` | New Pixi session, and which computer it works on |
| `personality.ts` | how he talks: a text of his own, the one he comes with, and going back |
| `character.ts` | what the agent reads of who it is where he lives: his personality, and beside it only what is no matter of taste |
| `looks/`, `looks.ts` | the ready looks, one JSON file each, and how a changed one is put together ([docs/looks.md](docs/looks.md)) |
| `body/src/life.rs` | how he moves |
| `body/src/look.rs`, `form.rs` | a look read and checked, and made of clay at one moment |
| `body/src/clay.rs`, `blocks.rs`, `grain.rs` | the clay: rolled, pressed and dented |
| `body/src/system/` | what each system has of its own: windows, drawing, the bubble |

## Work on it

```sh
npm install --ignore-scripts
(cd body && cargo test && cargo build --release)   # on Linux: his body without a desktop, which the tests use
npm run check && npm test
```

`PIXI_BODY_MACOS` and `PIXI_BODY_WINDOWS` name a program built by hand. `cargo run --release --example sheet -- ../looks sheet.ppm`
in `body/` checks the looks and draws them without a desktop, `scripts/body.py` starts a body and talks to it.

### His ears on a Mac

`ears/` is a program of its own, a small Pixi.app that his body carries (`body/ears/`) and lays beside itself: macOS then asks for the
microphone in his name. It is signed ad hoc, so macOS takes every other build for a stranger and asks again. Build it anew
(`scripts/build-ears.sh`, on a Mac) only when `ears/` changed, and commit what comes out.

### A new body

His body is built on GitHub and downloaded from there, as most computers can't build it. The plugin runs exactly the one `body.json`
names, by version and SHA-256, for the Mac (one file for both chips) and Windows.

1. Raise `BODY` in `body/src/wire.rs` (`body-v12`) and commit.
2. `git tag body-v12 && git push origin refs/tags/body-v12`: the Body workflow builds, checks and publishes both.
3. Put the tag and the two SHA-256 it shows into `body.json`, and commit.

A copy of the plugin can bring its own instead, where nothing is released: `"file": "bodies/pixi-macos"` beside the hash in `body.json`.

By hand: `scripts/build-body.sh` on a Mac, `scripts/build-body-windows.ps1` on Windows, then `scripts/check-body.mjs`.

MIT. The way a program is put on a machine comes from the computer use plugin.
