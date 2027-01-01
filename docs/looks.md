# Looks

A look is one JSON object: data, no code. It says only what differs from what it is laid over, and everything in it has a
name. The ready ones are in `looks/`; a new one is one more file there, named in `looks.ts`.

A person's Pixi is a ready look and changes on it. The same rule puts everything together: a group is changed part by part,
`null` takes a part away, a number, a text or a list replaces what was there. `looks/base.json` lies under every look: the
logo's blocks and colours, two hands, and what each mood does.

```json
{
	"name": "Pip",
	"about": "Two big eyes, a button nose, a feather that never sits still.",
	"speaks": "Short and curious.",
	"colours": { "nose": "#d9635f" },
	"eyes": {
		"left": { "at": [120, 40, 86], "size": [66, 72, 40], "pupil": 0.4 },
		"right": { "at": [300, 40, 86], "size": [66, 72, 40], "pupil": 0.4 }
	},
	"solids": {
		"nose": { "at": [210, 96, 90], "size": [16, 13, 12], "colour": "nose" },
		"feather": {
			"kind": "roll", "at": [210, -10, 0], "by": [230, -70, 0], "to": [280, -90, 0], "thick": [9, 14, 5], "colour": "blue",
			"moves": [{ "turn": 8, "every": 1.6, "in": ["calm", "happy"] }]
		}
	},
	"when": {
		"sad": { "eyes": { "*": { "upper": 0.4 } }, "solids": { "tear": { "at": [150, 120, 100], "size": [9, 13, 8], "colour": "blue" } } },
		"sleep": { "solids": { "feather": { "to": [250, -30, 0] } } }
	}
}
```

## Places

`[x, y, z]` in the logo's units: 140 are one of its cells. x goes right, **y goes down**, z towards the viewer. The red block
reaches from 0, 0 to 420, 280, he stands on y = 560, and the front of the blocks is at z = 75 (half of `clay.depth`). Things
on his face are at z 70 to 110. Angles are degrees, clockwise as the viewer sees it.

`on` says what a part moves with: `body`, `red`, `blue`, `yellow`, `ground`, a hand (`"left hand"`) or an eye (`"left eye"`).
On a hand or an eye the place counts from its middle. "Left" is where the viewer sees it.

A colour is a name from `colours` or `"#d9a93a"`. Changing `colours.red` recolours all that is red.

## From another look

`eyes`, `hands` and `extras` (everything else on him: mouth, ears, hat) can be another ready look's, whole and in every mood. That is not in the
JSON but beside it: `look_change({ look: "monday", eyes: "drama" })`, and the changes are laid over what comes out.

## What there is

| Group | A part is | Its fields |
| --- | --- | --- |
| `clay` | how his clay is worked | `round` 4 to 66: how round the blocks are · `depth` 60 to 260 · `lump` 0 to 20: how far out of true · `uneven` 0 to 0.3: rolled pieces · `lumps` 0 to 2: both together · `seed`: another hand's work · `dents`: up to 16 of `[block 0 to 2, x, y up from the ground, z, wide, deep]` |
| `blocks` | `red`, `blue`, `yellow` | `colour`, `turn` around the place `around`, `by` (moved), `moves` |
| `hold` | how he holds himself | `yaw`, `pitch`, `roll` · `bend` -0.5 to 0.5 · `squash` 0.5 to 1.4 · `hop` `[high, seconds]` · `sway` `[degrees, seconds]` · `jitter` 0 to 20 · `pull` `[x, y, right, down, wide]`: clay pulled out · `grip`: where somebody holds him |
| `eyes` | up to 6, any names | `kind` `ball`, `dot` · `on`, `at`, `size` · `pupil` 0.05 to 0.95 · `slit` `[wide, high]` · `reach` · `thick` · `white`, `ink`, `lid` · `upper`, `lower` 0 to 1: how far the lids are closed · `tilt` · `awake`: sleep and blinks don't shut it · `stalk` `[x, y, thick at the foot, at the eye]` · `moves` |
| `brows` | up to 6 | `on`, `at`, `wide`, `bent`, `thick` `[ends, middle]`, `colour`, `lean` (the outer end falls), `lift`, `moves` |
| `hands` | up to 6 | `kind` `glove`, `paddle`, `dough`, `mitt`, `bare` (an arm alone) · `on`, `shoulder`: where the arm begins · `at`: where the hand is · `turn`: 0 with the fingers up · `fingers` `open`, `fist`, `rest`, `point` · `flip` · `size` · `colour`, `arm`: its colours · `thick` `[shoulder, hand]`, 0: no arm · `bend`, `elbow` · `moves` |
| `solids` | up to 60: anything else, from a hat to a cup | `kind` `ball`, `bar`, `roll`, `wheel` · `on`, `at`, `colour`, `shine` 0 to 3 · `size`: a ball's from its middle, a bar's whole · `round`, `turn` `[nod, turn, lean]` · a roll goes from `at` over `by` to `to` (which moves with `onto`), `thick` `[start, middle, end]`, `flat` · a wheel is turned: `shape`, 2 to 12 of `[how far out, how high]` · `drift`: how far it goes with where he looks · `part` `eyes`, `hands`: what it goes with when somebody else's are put on him; what is on a hand or an eye goes with it anyway · `moves` |

`name`, `about` and `speaks` are texts. `speaks`, up to 600 characters, is how he talks: the agent of his session reads it before every
answer and talks so itself, there and in his bubble ("Tired, dry, resigned. Helps anyway."). All of them are dry and now and then funny by
themselves (`character.ts`); this line colours that, and wins where the two differ ("Never sarcastic.", "No jokes."). `"speaks": ""` for no manner at all.

## Moods

`when` holds changes for what he feels and does. First comes what he feels: `happy`, `love`, `sad`, `angry`, `surprised`, `sleepy`,
`think`, `sleep`, and `listens`, `hears`, `speaks` (below, "By voice"). Over it comes what he does: `walk`, `sit`, `held`, `fall`, `cling`, `dizzy`, `wave`, `habit` (a small thing he
does now and then). What a mood changes glides there; what can't be half way changes at once.

- `"*"` changes every part of a group: `"eyes": { "*": { "upper": 0.3 } }`. The parts named come after it.
- A part he doesn't have comes with a mood when it says where it is (`at`). One the look took away stays away.
- `hold.gaze` `[right, down]`, each -1 to 1, is where he looks, whatever is around him.
- `clay` stays the same in every mood.
- Lids shut in sleep and blinks come by themselves, and so does the look of his eyes. A ball can't be a glad arc: give the eye
  `"kind": "dot"` in that mood.

## Thinking

While the session works he does small things, one after the other, never in the same order. Each is a beat in `thinks`, by a name
of your own; what it changes is laid over the mood `think`:

```json
"thinks": {
	"paces": { "lasts": [5, 7], "often": 2.5, "walks": 46, "change": { "hold": { "gaze": [0.5, 0.6] } } },
	"idea": { "lasts": [1.1, 1.1], "often": 0.6, "then": "drops", "change": { "brows": { "*": { "lift": 34 } } } },
	"drops": { "lasts": [1.7, 2.2], "only": true, "change": { "hold": { "squash": 0.92, "gaze": [0, 0.9] } } },
	"impatient": { "lasts": [3, 4], "from": 30, "change": { "blocks": { "yellow": { "moves": [{ "shift": [0, 16], "every": 0.42, "one_way": true }] } } } }
}
```

| Field | |
| --- | --- |
| `lasts` | seconds, at least and at most, 0.3 to 60 |
| `often` | how often it comes beside the others, 1 if not said; the one with the most is his first |
| `from` | only once he has thought so many seconds; then it comes next |
| `then` | the beat that follows it; without it any may, but not one of the last two |
| `only` | never by itself, only after another |
| `walks` | he walks to and fro meanwhile, so many of his own points each way (he is 80 high), and is back before the next |
| `change` | as in `when` |

- `aha` comes when the answer is there, and what it says is `then`: a clear end, after which he looks at the person.
- `waits` is how he stands while the session waits for somebody's yes. He asks with it now and then and stands still in between.
- Over him hang his thoughts, three balls; reading, writing, running a command and waiting each have a sign there, the same for
  every look. `"hold": { "dots": false }` leaves the balls out; a solid with `"part": "thoughts"` stands in for them and goes when
  a sign comes.
- `looks/base.json` has beats for every look that has a `left` and a `right` hand. `null` takes one away, as everywhere.
- Where the system is set to less motion there are no beats: only the mood `think` and the thoughts or the sign.

## On the side

While something runs in the background he does it with one hand, and his face stays with whoever he talks with: he leafs through a book,
writes on a pad, holds a small screen or a sign with a question mark, or has three thoughts go round. Two or three things he keeps in
the air, of more two and a number. The things are the same for every look, in its colours. `aside` says how he holds them:

```json
"aside": {
	"hand": "left", "at": [-142, 344, 70], "bend": -34, "elbow": [0, 0, 30],
	"done": { "brows": { "*": { "lift": 26 } } },
	"failed": { "hold": { "gaze": [-0.55, 0.6] } }
}
```

| Field | |
| --- | --- |
| `hand` | the name of the hand that does it. Without it, or where he has no such hand, it is the one that begins furthest to the left; where there is none there, the things float beside him |
| `at` | where the thing is; his hand goes there |
| `bend`, `elbow` | how the arm is held meanwhile, as in `hands` |
| `done`, `failed` | what changes for two seconds when one is done or went wrong, as in `when`, while his mood is calm: a tick he tosses up, a cross that falls |

- The hand leaves what it does in a mood for that; the other one does all of it.
- Where he hangs, falls or is carried he holds on to one thing, and to none while that hand is up.
- `looks/base.json` has all of it, so a look needs `aside` only where its hands are somewhere else.
- It goes with the hands when another look's are put on him.

## By voice

In a conversation he has three moods more. They count while his mood is calm; `hears` and `speaks` also come before what he thinks about.

| Mood | When |
| --- | --- |
| `listens` | the microphone is open and nobody speaks. It lasts minutes: what moves in it moves for a moment every twenty seconds, and in between only his eyes blink |
| `hears` | somebody speaks to him now |
| `speaks` | he says something, also outside a conversation |

A part's `voice` moves it with what he says, whatever his mood is then, on a rhythm of its own with a breath after each sentence:

```json
"solids": { "mouth": { "at": [210, 104, 92], "size": [28, 6, 8], "colour": "ink", "voice": { "grow": [0.1, 2.8] } } },
"blocks": { "red": { "voice": { "turn": -8.5 } } }
```

| Field | How far it goes where he is loudest |
| --- | --- |
| `turn` | degrees clockwise, -90 to 90 |
| `shift` | `[right, up]` |
| `grow` | `[wide, high]`: larger by this part of its size, -0.9 to 5. A flat ball opens as a mouth. For balls, bars and eyes that are balls |
| `turns` | `[1, 3]`: only the first of every three sentences, for heads that take turns (`looks/trio.json`) |

- A look without a mouth talks with the red block, which goes up and down as a puppet's: so says `looks/base.json`. One with a
  mouth of its own takes that away: `"blocks": { "red": { "voice": null } }`.
- A mouth that is a line can't open. Take the line away in `speaks` and bring a flat ball: `"mouth": null, "open": { "at": … }`.
- Where the system is set to less motion he has the face of each and nothing moves, the mouth neither.

## Moves

A part may have one or two small repeated movements:
`{ "turn": degrees, "shift": [right, up], "every": seconds, "after": 0 to 1, "one_way": true, "in": ["calm"] }`. `every` is 0.17
to 20; `after` starts one later than another; without `in` it moves in all moods. In rest they play now and then for a moment, asleep
never. Nothing else moves by itself: no curves, no scripts.

What a move turns takes nothing with it but what is `on` it, and only a hand or an eye has things on it. A tail with a white tip is a
`bare` hand called "tail" with a ball on "tail hand" (`looks/whiskers.json`).

## What he can wear

He is checked in every mood before he puts a look on, and one that fails is refused with the place and what is allowed there:
`eyes.left.pupil is 7, it goes from 0.05 to 0.95`. Besides the bounds above:

- at most 10,000 triangles in every mood (the ready ones take 3,300 to 8,200),
- nothing reaches out of his canvas in any mood: 1.3 times his height to each side of his middle, 0.8 above his head, 0.7
  below the ground (he is drawn 80 points high whatever his look, a tall hat makes the rest smaller),
- the changes on a look are at most 32 KB, and no number is beyond 1,000.

A field with a wrong name is an error, so a typing mistake never passes in silence.
