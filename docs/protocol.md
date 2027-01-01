# The body's protocol

The body is one program on the computer it is seen on (`body/`). The plugin starts it over the machine's own connection,
without arguments, and talks to it over its standard input and output. `body/src/wire.rs` is the body's side.

## Frames

Both ways, one after the other, numbers little endian:

| Bytes | What |
| --- | --- |
| 4 | the length of what follows, 5 to 1,048,576 |
| 1 | the kind |
| 4 | the id: a request's own, chosen by the plugin, which its answer carries too; else 0 |
| the rest | JSON |

| Kind | From | Body |
| --- | --- | --- |
| 1 hello | body, once and first | `{ protocol: 1, version, system: "macos" \| "windows" \| "linux" }` |
| 2 request | plugin | `{ do, … }` |
| 3 answer | body | the answer |
| 4 failure | body | `{ code, message }`, instead of an answer |
| 5 event | body | `{ event, … }` |
| 6 voice | plugin | sound, not JSON: what he says aloud, 16 bit samples of one channel, little endian; the id is their number a second |
| 7 heard | body | sound, not JSON: what the microphone hears while it is open, 16,000 samples a second, else as 6 |

When its input ends, the body ends. Logs go to standard error.

## Requests

| `do` | Takes | Answers |
| --- | --- | --- |
| `ping` | | `{}` |
| `wear` | `look`: a finished look (`looks.md`), `size`: 0.6 to 2 | `{}`: he has it on. He isn't seen before his first |
| `look` | | `{ on, windows, hidden }`: the window he is on or `null`, those he sees from front to back, and whether he can be seen |
| `say` | `text`, `hint` | `{}` at once. The bubble goes by itself; `hint` is what its empty field says |
| `ask` | `ask` (an id), `text`, `buttons`, `hint` | `{}` at once. It stands until answered: `buttons`, or without any a field |
| `unask` | `ask` | `{}` |
| `go` | `window`: its number, its app's name, or a part of either name | `{ on }` once he is there |
| `mood` | `mood`: `calm`, `happy`, `sad`, `angry`, `love`, `surprised`, `sleepy`; `seconds` | `{}` |
| `hush` | | `{}`: what he says aloud stops at once |
| `show` | `mine`, `text`, `thinks`, `open` | `{}`: what the person said and his answer, or that one is on its way, stand in the bubble. `open`: it opens for them, as with `say` |
| `talk` | `can`: whether there is speech to talk and dictate with, `mode`: `write` (nothing is on), `talk`, `dictate`, `mic`: the microphone is open, `voice`: his answers are heard, `key`: a letter | `{}`: it stands so. While one is on the key mutes the microphone, with Control, Option and Command on a Mac, Ctrl, Alt and Shift on Windows. `hidden`: he can't be seen |
| `looks` | `on` | `{}`: whether he looks at a window he is set down on, and tells of it |
| `aside` | `now`: a list of `{ id, work, name, seconds }`, `ended`: `done`, `failed` or left out | `{}`: all he does on the side now, each since so many seconds, and how what is no longer there ended |
| `phase` | `phase`: `starting`, `listening`, `hearing`, `thinking`, `speaking` | `{}`: what goes on meanwhile, for his face and his light |
| `dictated` | `text`, `done` | `{}`: words for the end of the field, in place of the last that weren't `done` |
| `busy` | `on`, `work`: `think` (as if left out), `read`, `write`, `run`, `wait`; `answered` | `{}`: he thinks, under a sign for what the session does. Off with `answered` he is glad of the answer, then looks at the person; without it he only stops |

A window is `{ window, app, title, frame: [x, y, width, height] }`; `title` is empty where the system doesn't tell.

| Failure | Means |
| --- | --- |
| `no_window` | no window of that name can be seen |
| `covered` | it is there, but nothing of it he could stand on |
| `hidden` | he can't be seen now: the screen is locked or off, or an app fills it; also said to one on his way |
| `lost` | it went away before he got there, or somebody picked him up |
| `bad_look` | where the look is wrong and what is allowed there; he keeps what he has on |
| `bad_request` | it can't be read |

## Events

| `event` | With | When |
| --- | --- | --- |
| `clicked` | | somebody clicked him; his bubble opens or closes |
| `said` | `text` | somebody wrote to him |
| `answered` | `ask`, and `button`, `text` or `closed: true` | a question was answered or closed |
| `dropped` | `window`, with `pid`, the process, and `at`, where in the window | somebody set him down on a window and left him there. Until the next `busy` he looks at it |
| `stopped` | `id` | somebody stopped something he does on the side |
| `thrown` | | somebody threw him |
| `talk` | `mode`, `mic`, `voice` | somebody used the buttons in his bubble or the key, or it ended as nobody is there: the screen is locked, or the computer slept. It is done already; only where there is no speech (`can`) it is a wish, nothing began and no microphone is open |
| `mic` | `is`: `closed`, `asks`, `open`, `denied`, `missing` | what became of the microphone |
| `hushed` | | the light in his bubble stopped what he said aloud, or nobody can hear him now: the screen is locked, or somebody is in a call |
