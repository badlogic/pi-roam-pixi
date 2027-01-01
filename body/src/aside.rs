//! What he does on the side while he is free: with one hand, as somebody leafs through papers during a chat. Here is what he has on
//! the go and where he is in it; `things.rs` forms it.

use crate::life::POSE;
use crate::wire::{End, Work};

/// As many things he keeps in the air; of more he shows three and a number.
pub const SHOWN: usize = 4;
/// How long a thing takes to come, and its last moment: then it is gone.
const COMES: f32 = 0.5;
pub const ENDS: f32 = 2.0;
/// It may last an hour: he does something for a moment and holds still until the next, as clay does between two pictures.
const WORKS: f32 = 1.5;
const EVERY: f32 = 6.0;
/// How long a picture of it is held.
const HELD: f32 = 1.0 / 6.0;

/// All he does on the side.
#[derive(Clone, Debug, Default)]
pub struct Aside {
    /// Each thing, and since when he does it, on his clock.
    now: Vec<(Work, f32)>,
    /// How the last that is over ended, and when.
    ended: Option<(End, f32)>,
}

/// What of it is in a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub things: [Option<Work>; SHOWN],
    /// How many there are when that is more than are shown, else 0.
    pub many: usize,
    /// How far his hand is at it, 0 to 1.
    pub at_it: f32,
    /// How long he has done it, in seconds; it stands while he holds still.
    pub t: f32,
    /// One is over: how, and how far its last moment is, 0 to 1.
    pub end: Option<(End, f32)>,
}

impl Shown {
    pub fn is_empty(&self) -> bool {
        self.things[0].is_none() && self.end.is_none()
    }

    pub fn count(&self) -> usize {
        self.things.iter().flatten().count()
    }
}

impl Aside {
    /// The plugin says what there is now; `ended`: how the one that is missing since then ended.
    pub fn set(&mut self, works: &[Work], ended: Option<End>, time: f32) {
        self.now = works.iter().enumerate().map(|(i, work)| (*work, self.now.get(i).map_or(time, |(_, since)| *since))).collect();
        if let Some(ended) = ended {
            self.ended = Some((ended, time));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.now.is_empty() && self.ended.is_none()
    }

    /// Lets go of a last moment that is over.
    pub fn step(&mut self, time: f32) {
        if self.ended.is_some_and(|(_, since)| time - since >= ENDS) {
            self.ended = None;
            // What goes on comes to his hand again.
            self.now.iter_mut().for_each(|(_, since)| *since = time);
        }
    }

    /// Whether something comes or ends: then it moves as he does.
    fn is_changing(&self, time: f32) -> bool {
        self.ended.is_some() || self.now.iter().any(|(_, since)| time - since < COMES)
    }

    /// In how many seconds another picture of it is due.
    pub fn next(&self, time: f32) -> f32 {
        let far = time % EVERY;
        match () {
            () if self.is_empty() => f32::MAX,
            () if self.is_changing(time) => POSE,
            () if far < WORKS => HELD,
            () => EVERY - far,
        }
    }

    /// It at `time`; `lively`: not where the system is set to less motion.
    pub fn at(&self, time: f32, lively: bool) -> Shown {
        let mut all = Shown::default();
        if self.is_empty() {
            return all;
        }
        let worked = (time / EVERY).floor() * WORKS + (time % EVERY).min(WORKS);
        all.t = if !lively { 0.0 } else if self.is_changing(time) { worked } else { (worked / HELD).floor() * HELD };
        if let Some((end, since)) = self.ended {
            let far = ((time - since) / ENDS).clamp(0.0, 1.0);
            let far = if lively { (far * ENDS / POSE).floor() * POSE / ENDS } else { 0.5 };
            // His hand goes back in the last quarter, where nothing else waits for it.
            all.at_it = if lively && self.now.is_empty() { crate::space::soft((1.0 - far) * 4.0) } else { 1.0 };
            all.end = Some((end, far));
            return all;
        }
        let since = self.now.iter().map(|(_, since)| *since).fold(f32::MAX, f32::min);
        all.at_it = if lively { crate::space::soft((time - since + POSE) / COMES) } else { 1.0 };
        let shown = if self.now.len() > SHOWN { SHOWN - 1 } else { self.now.len() };
        for (place, (work, _)) in all.things.iter_mut().zip(&self.now[..shown]) {
            *place = Some(*work);
        }
        all.many = if self.now.len() > SHOWN { self.now.len() } else { 0 };
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_nothing_to_do_nothing_is_ever_due() {
        let mut aside = Aside::default();
        assert_eq!((aside.next(3.0), aside.at(3.0, true)), (f32::MAX, Shown::default()));
        aside.set(&[Work::Read], None, 3.0);
        aside.set(&[], Some(End::Done), 9.0);
        assert_eq!(aside.at(9.5, true).end.unwrap().0, End::Done);
        aside.step(9.0 + ENDS + 0.01);
        assert!(aside.is_empty());
    }

    #[test]
    fn an_hour_of_it_is_few_pictures() {
        let mut aside = Aside::default();
        aside.set(&[Work::Run, Work::Write], None, 0.0);
        let (mut time, mut pictures, mut last) = (1.0, 0, aside.at(1.0, true));
        while time < 601.0 {
            time += aside.next(time).max(0.01);
            let now = aside.at(time, true);
            pictures += usize::from(now != last);
            last = now;
        }
        assert!((600..1200).contains(&pictures), "{pictures} in ten minutes");
        assert_eq!(aside.at(7.0, false), aside.at(300.0, false), "with less motion it stands still");
    }

    #[test]
    fn of_more_than_four_he_shows_three_and_a_number() {
        let mut aside = Aside::default();
        aside.set(&[Work::Think; 4], None, 0.0);
        assert_eq!((aside.at(5.0, true).count(), aside.at(5.0, true).many), (4, 0));
        aside.set(&[Work::Think; 7], None, 5.0);
        assert_eq!((aside.at(9.0, true).count(), aside.at(9.0, true).many), (3, 7));
    }

    #[test]
    fn what_is_over_has_its_moment_and_the_rest_goes_on() {
        let mut aside = Aside::default();
        aside.set(&[Work::Read, Work::Run], None, 0.0);
        aside.set(&[Work::Run], Some(End::Failed), 5.0);
        assert_eq!((aside.at(5.5, true).count(), aside.at(5.5, true).at_it), (0, 1.0));
        aside.step(5.0 + ENDS);
        assert_eq!(aside.at(8.0, true).things[0], Some(Work::Run));
    }
}
