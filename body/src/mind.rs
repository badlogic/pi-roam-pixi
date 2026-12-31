//! What he does while the session works: small beats that follow each other in changing order, as his look has them
//! (`thinks`, `docs/looks.md`), and the last one when the answer is there. It knows no look by name and draws nothing.

use crate::look::Beat;
use crate::wire::Work;

/// The beat for an answer; what comes after it is its `then`.
pub const AHA: &str = "aha";
/// How he stands while the session waits for somebody's yes.
pub const WAITS: &str = "waits";
/// He looks up like that before his first beat.
const BEGINS: f32 = 0.7;
/// Thinking this long he takes twice as long for everything.
const LONG: f32 = 180.0;

/// What he does while he thinks. All times are on his clock.
#[derive(Clone, Debug, Default)]
pub struct Mind {
    /// What the session does; none: nothing he thinks about.
    pub work: Option<Work>,
    /// When it began.
    since: f32,
    /// Which beat he is at, by its place in the look; none: the thinking face alone.
    now: Option<usize>,
    began: f32,
    until: f32,
    /// The answer is there: he does the last beats, then no more.
    ends: bool,
    /// The last two, which don't come next.
    last: [Option<usize>; 2],
    /// Those with a `from` that had their first time.
    came: Vec<usize>,
}

/// What a step of time brought.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Same,
    /// Another beat; so far he walks for it, each way, 0: not at all.
    Next(f32),
}

impl Mind {
    /// Whether he shows it: also for the moment after, when the answer is there.
    pub fn is_on(&self) -> bool {
        self.work.is_some() || self.ends
    }

    pub fn beat(&self) -> Option<usize> {
        self.now
    }

    /// For how long he is at this beat, and at it all.
    pub fn times(&self, time: f32) -> (f32, f32) {
        (time - self.began, time - self.since)
    }

    /// The session began, goes on with something else, or is done; `answered`: with an answer for him to be glad of.
    pub fn works(&mut self, work: Option<Work>, answered: bool, time: f32, beats: &[(String, Beat)]) {
        match (self.work, work) {
            (None, Some(is)) => {
                *self = Mind { work, since: time, began: time, until: time + BEGINS, ..Mind::default() };
                if let (Work::Wait, Some(waits)) = (is, place(beats, WAITS)) {
                    self.take(waits, time, beats, 0.5);
                }
            }
            (Some(_), None) => {
                self.work = None;
                let aha = place(beats, AHA).filter(|_| answered);
                self.ends = aha.is_some();
                match aha {
                    Some(aha) => self.take(aha, time, beats, 0.5),
                    None => self.now = None,
                }
            }
            (Some(was), Some(is)) if (was == Work::Wait) != (is == Work::Wait) => {
                self.work = work;
                // Waiting is one pose; after it he begins to think anew.
                self.now = None;
                (self.began, self.until) = (time, time + BEGINS);
                if let (Work::Wait, Some(waits)) = (is, place(beats, WAITS)) {
                    self.take(waits, time, beats, 0.5);
                }
            }
            _ => self.work = work,
        }
    }

    /// Nothing more of it: his look changed, or somebody took him up.
    pub fn rest(&mut self, time: f32) {
        self.ends = false;
        self.now = None;
        (self.began, self.until) = (time, time + BEGINS);
        self.last = [None; 2];
        self.came.clear();
    }

    /// Whether it is time for another beat.
    pub fn is_due(&self, time: f32) -> bool {
        self.is_on() && time >= self.until && (self.work != Some(Work::Wait) || self.now.is_none())
    }

    /// Goes on in time. `dice`: numbers from 0 to 1.
    pub fn step(&mut self, time: f32, beats: &[(String, Beat)], mut dice: impl FnMut() -> f32) -> Turn {
        if !self.is_due(time) {
            return Turn::Same;
        }
        if self.work == Some(Work::Wait) {
            // Somebody took him up while he waited.
            let Some(waits) = place(beats, WAITS) else { return Turn::Same };
            self.take(waits, time, beats, 0.5);
            return Turn::Next(0.0);
        }
        let next = self.now.and_then(|now| beats.get(now)).and_then(|(_, beat)| beat.then.as_deref()).and_then(|then| place(beats, then));
        if self.ends && next.is_none() {
            self.ends = false;
            self.now = None;
            return Turn::Next(0.0);
        }
        let Some(next) = next.or_else(|| self.choose(time - self.since, beats, dice())) else { return Turn::Same };
        self.take(next, time, beats, dice());
        Turn::Next(beats[next].1.walks)
    }

    fn take(&mut self, next: usize, time: f32, beats: &[(String, Beat)], dice: f32) {
        let beat = &beats[next].1;
        let slow = if time - self.since > LONG && !self.ends { 2.0 } else { 1.0 };
        self.now = Some(next);
        self.began = time;
        self.until = time + (beat.lasts[0] + (beat.lasts[1] - beat.lasts[0]) * dice) * slow;
        if !beat.only {
            self.last = [self.last[1], Some(next)];
        }
        if beat.from > 0.0 && !self.came.contains(&next) {
            self.came.push(next);
        }
    }

    /// His own at first; then one whose time has come for the first time, else any but the last two, by how often each comes.
    fn choose(&self, thinks: f32, beats: &[(String, Beat)], dice: f32) -> Option<usize> {
        let may = |i: &usize| {
            let (name, beat) = &beats[*i];
            !beat.only && name != AHA && name != WAITS && thinks >= beat.from
        };
        let all: Vec<usize> = (0..beats.len()).filter(may).collect();
        let often = |i: &usize| beats[*i].1.often;
        if self.last == [None; 2] {
            // The first of those that come most.
            return all.iter().copied().reduce(|a, b| if often(&b) > often(&a) { b } else { a });
        }
        if let Some(first) = all.iter().find(|i| beats[**i].1.from > 0.0 && !self.came.contains(i)) {
            return Some(*first);
        }
        let skipped = if all.len() > 2 { &self.last[..] } else { &self.last[1..] };
        let some: Vec<usize> = all.iter().copied().filter(|i| !skipped.contains(&Some(*i))).collect();
        let from = if some.is_empty() { &all } else { &some };
        let mut left = dice * from.iter().map(often).sum::<f32>();
        from.iter().copied().find(|i| {
            left -= often(i);
            left <= 0.0
        })
    }
}

fn place(beats: &[(String, Beat)], name: &str) -> Option<usize> {
    beats.iter().position(|(beat, _)| beat == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beats() -> Vec<(String, Beat)> {
        let beat = |name: &str, from: f32, only: bool, then: Option<&str>| (name.to_string(), Beat { lasts: [2.0, 3.0], from, only, then: then.map(str::to_string), ..Beat::default() });
        vec![beat("aha", 0.0, true, Some("tells")), beat("chin", 0.0, false, None), beat("drops", 0.0, true, None), beat("idea", 0.0, false, Some("drops")), beat("pace", 0.0, false, None), beat("sulks", 30.0, false, None), beat("tells", 0.0, true, None), beat("waits", 0.0, true, None)]
    }

    /// The names of what he does in `seconds`, from `time` on.
    fn plays(mind: &mut Mind, time: &mut f32, seconds: f32, beats: &[(String, Beat)]) -> Vec<String> {
        let (mut names, mut seed) = (Vec::new(), 7_u32);
        let until = *time + seconds;
        while *time < until {
            *time += 0.1;
            let turn = mind.step(*time, beats, || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as f32 / (1 << 24) as f32
            });
            if turn != Turn::Same {
                names.push(mind.beat().map_or(String::new(), |i| beats[i].0.clone()));
            }
        }
        names
    }

    #[test]
    fn beats_change_and_none_comes_again_soon() {
        let (beats, mut mind, mut time) = (beats(), Mind::default(), 0.0);
        mind.works(Some(Work::Think), false, time, &beats);
        let names = plays(&mut mind, &mut time, 120.0, &beats);
        assert!(names.len() > 30, "{names:?}");
        for pair in names.windows(2) {
            assert_ne!(pair[0], pair[1], "{names:?}");
            assert_eq!(pair[0] == "idea", pair[1] == "drops", "an idea is dropped, and nothing else is: {names:?}");
        }
        for name in ["chin", "idea", "pace", "sulks"] {
            assert!(names.iter().filter(|n| *n == name).count() > 2, "{name}: {names:?}");
        }
        assert!(!names.iter().any(|n| n == "aha" || n == "tells" || n == "waits"));
    }

    #[test]
    fn what_takes_patience_comes_when_it_is_time() {
        let (beats, mut mind, mut time) = (beats(), Mind::default(), 0.0);
        mind.works(Some(Work::Think), false, time, &beats);
        assert!(!plays(&mut mind, &mut time, 29.0, &beats).contains(&"sulks".into()));
        assert!(plays(&mut mind, &mut time, 7.0, &beats).contains(&"sulks".into()));
    }

    #[test]
    fn an_answer_ends_it_with_aha_and_without_one_he_only_stops() {
        let (beats, mut mind, mut time) = (beats(), Mind::default(), 0.0);
        mind.works(Some(Work::Think), false, time, &beats);
        plays(&mut mind, &mut time, 10.0, &beats);
        mind.works(None, true, time, &beats);
        assert_eq!(beats[mind.beat().unwrap()].0, "aha");
        assert_eq!(plays(&mut mind, &mut time, 10.0, &beats), ["tells", ""]);
        assert!(!mind.is_on());
        mind.works(Some(Work::Think), false, time, &beats);
        mind.works(None, false, time, &beats);
        assert!(!mind.is_on());
    }

    #[test]
    fn he_waits_in_one_pose_and_thinks_on_after() {
        let (beats, mut mind, mut time) = (beats(), Mind::default(), 0.0);
        mind.works(Some(Work::Read), false, time, &beats);
        plays(&mut mind, &mut time, 5.0, &beats);
        mind.works(Some(Work::Wait), false, time, &beats);
        assert_eq!(beats[mind.beat().unwrap()].0, "waits");
        assert!(plays(&mut mind, &mut time, 60.0, &beats).is_empty());
        mind.works(Some(Work::Run), false, time, &beats);
        assert!(!plays(&mut mind, &mut time, 10.0, &beats).is_empty());
    }
}
