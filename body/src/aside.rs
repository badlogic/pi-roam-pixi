//! What he does on the side while he is free: with one hand, as somebody leafs through papers during a chat. Here is what he has on
//! the go and where he is in it; `things.rs` forms it. Hanging he has no other pose for the session's own work: it is among them then.

use crate::life::POSE;
use crate::wire::{Aside, Ended, Work};

/// As many things he keeps in the air; of more he shows two and a number.
pub const SHOWN: usize = 3;
/// How long a thing takes to come, and its last moment: then it is gone.
const COMES: f32 = 0.5;
const ENDS: f32 = 2.0;
/// It may last an hour: he does something for a moment and holds still until the next, as clay does between two pictures.
const WORKS: f32 = 1.5;
const EVERY: f32 = 4.0;
/// How long a picture of it is held.
const HELD: f32 = 1.0 / 6.0;

/// All he does on the side, as the program keeps it: each thing and since when, and how the last that is over ended and when, on his
/// clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct OnTheSide<'a> {
    pub now: &'a [(Aside, f32)],
    pub ended: Option<(Ended, f32)>,
    /// The session's own work, while he hangs.
    pub own: Option<Own>,
    /// See `Shown::off`.
    pub off: f32,
}

/// What the session itself does: since when, and since when no more, on his clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub work: Work,
    pub since: f32,
    pub over: Option<f32>,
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
    pub end: Option<(Ended, f32)>,
    /// So much of his canvas is off the screen to his left, in points: what he has there comes closer.
    pub off: f32,
}

/// How he hangs on by one hand, the other at a thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hangs {
    /// How far he leans and sways around that hand, in radians.
    pub swing: f32,
    /// How far along the edge it has hold, 0 to 1, and how far it is off it just now.
    pub along: f32,
    pub lifts: f32,
}

impl Shown {
    /// How he hangs on by one hand now: with each thing he does he sways once, to one side and then the other, and with every third he
    /// shifts his grip. Between them he hangs still.
    pub fn hangs(&self) -> Hangs {
        const LEANS: f32 = 0.09;
        const SWAYS: f32 = 0.05;
        let (n, far) = ((self.t / WORKS) as u32, (self.t / WORKS).fract());
        let there = |n: u32| (n / 3 % 2) as f32;
        let shifts = if n % 3 == 2 { crate::space::soft((far * 2.0 - 0.5).clamp(0.0, 1.0)) } else { 0.0 };
        Hangs {
            swing: self.at_it * (LEANS + SWAYS * (self.t / WORKS * std::f32::consts::PI).sin()),
            along: self.at_it * crate::space::mix(there(n), there(n + 1), shifts),
            lifts: (shifts * std::f32::consts::PI).sin(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.things[0].is_none() && self.end.is_none()
    }

    pub fn count(&self) -> usize {
        self.things.iter().flatten().count()
    }
}

impl OnTheSide<'_> {
    /// The last moment of one, while it is one: how it ended, and since when.
    fn end(&self, time: f32) -> Option<(Ended, f32)> {
        self.ended.filter(|(_, since)| time - since < ENDS)
    }

    /// Since when a thing is in his hand: after another's last moment all come to it again.
    fn came(&self, since: f32) -> f32 {
        self.ended.map_or(since, |(_, ended)| since.max(ended + ENDS))
    }

    /// The session's own, also while it goes: when nothing else is in his hand it takes a moment.
    fn own(&self, time: f32) -> Option<Own> {
        self.own.filter(|own| own.over.is_none_or(|over| self.now.is_empty() && time - over < COMES))
    }

    /// All there is to show, the session's own first.
    fn all(&self, time: f32) -> impl Iterator<Item = (Work, f32)> {
        self.own(time).map(|own| (own.work, own.since)).into_iter().chain(self.now.iter().map(|(aside, since)| (aside.work, *since)))
    }

    /// Whether something comes or ends: then it moves as he does.
    fn is_changing(&self, time: f32) -> bool {
        self.end(time).is_some() || self.own(time).is_some_and(|own| own.over.is_some()) || self.all(time).any(|(_, since)| time - self.came(since) < COMES)
    }

    /// In how many seconds another picture of it is due.
    pub fn next(&self, time: f32) -> f32 {
        let far = time % EVERY;
        match () {
            () if self.is_changing(time) => POSE,
            () if self.all(time).next().is_none() => f32::MAX,
            () if far < WORKS => HELD,
            () => EVERY - far,
        }
    }

    /// It at `time`; `lively`: not where the system is set to less motion.
    pub fn at(&self, time: f32, lively: bool) -> Shown {
        let mut all = Shown::default();
        let end = self.end(time);
        let count = self.all(time).count();
        if count == 0 && end.is_none() {
            return all;
        }
        all.off = self.off;
        let worked = (time / EVERY).floor() * WORKS + (time % EVERY).min(WORKS);
        all.t = if !lively { 0.0 } else if self.is_changing(time) { worked } else { (worked / HELD).floor() * HELD };
        if let Some((end, since)) = end {
            let far = ((time - since) / ENDS).clamp(0.0, 1.0);
            let far = if lively { (far * ENDS / POSE).floor() * POSE / ENDS } else { 0.5 };
            // His hand goes back in the last quarter, where nothing else waits for it.
            all.at_it = if lively && count == 0 { crate::space::soft((1.0 - far) * 4.0) } else { 1.0 };
            all.end = Some((end, far));
            return all;
        }
        let since = self.all(time).map(|(_, since)| self.came(since)).fold(f32::MAX, f32::min);
        let goes = self.own(time).and_then(|own| own.over).map_or(1.0, |over| 1.0 - (time - over) / COMES);
        all.at_it = if lively { crate::space::soft(((time - since + POSE) / COMES).min(goes)) } else { 1.0 };
        let shown = if count > SHOWN { SHOWN - 1 } else { count };
        for (place, (work, _)) in all.things.iter_mut().zip(self.all(time).take(shown)) {
            *place = Some(work);
        }
        all.many = if count > SHOWN { count } else { 0 };
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(works: &[Work], since: f32) -> Vec<(Aside, f32)> {
        works.iter().enumerate().map(|(i, work)| (Aside { id: i.to_string(), work: *work, name: String::new(), seconds: 0.0 }, since)).collect()
    }

    #[test]
    fn with_nothing_to_do_nothing_is_ever_due() {
        let nothing = OnTheSide::default();
        assert_eq!((nothing.next(3.0), nothing.at(3.0, true)), (f32::MAX, Shown::default()));
        let over = OnTheSide { now: &[], ended: Some((Ended::Done, 9.0)), ..OnTheSide::default() };
        assert_eq!(over.at(9.5, true).end.unwrap().0, Ended::Done);
        assert_eq!((over.next(9.01 + ENDS), over.at(9.01 + ENDS, true)), (f32::MAX, Shown::default()));
    }

    #[test]
    fn an_hour_of_it_is_few_pictures() {
        let now = all(&[Work::Run, Work::Write], 0.0);
        let side = OnTheSide { now: &now, ..OnTheSide::default() };
        let (mut time, mut pictures, mut last) = (1.0, 0, side.at(1.0, true));
        while time < 601.0 {
            time += side.next(time).max(0.01);
            let now = side.at(time, true);
            pictures += usize::from(now != last);
            last = now;
        }
        assert!((900..1700).contains(&pictures), "{pictures} in ten minutes");
        assert_eq!(side.at(7.0, false), side.at(300.0, false), "with less motion it stands still");
    }

    #[test]
    fn of_more_than_three_he_shows_two_and_a_number() {
        let (three, seven) = (all(&[Work::Think; 3], 0.0), all(&[Work::Think; 7], 0.0));
        let at = |now: &[(Aside, f32)]| OnTheSide { now, ..OnTheSide::default() }.at(5.0, true);
        assert_eq!((at(&three).count(), at(&three).many), (3, 0));
        assert_eq!((at(&seven).count(), at(&seven).many), (2, 7));
    }

    #[test]
    fn hanging_he_has_the_sessions_own_work_in_his_hand_and_lets_go_of_it_when_it_is_over() {
        let now = all(&[Work::Run; 3], 0.0);
        let own = |over| Some(Own { work: Work::Read, since: 1.0, over });
        let alone = |over| OnTheSide { own: own(over), ..OnTheSide::default() };
        assert_eq!((alone(None).at(5.0, true).things, alone(None).at(5.0, true).at_it), ([Some(Work::Read), None, None], 1.0));
        let goes = alone(Some(5.0)).at(5.3, true);
        assert!(goes.count() == 1 && (0.1..0.9).contains(&goes.at_it), "{goes:?}");
        assert_eq!((alone(Some(5.0)).next(5.3), alone(Some(5.0)).next(5.6)), (POSE, f32::MAX));
        assert!(alone(Some(5.0)).at(5.6, true).is_empty());
        let with = |now, over| OnTheSide { now, own: own(over), ..OnTheSide::default() }.at(5.1, true);
        assert_eq!((with(&now[..1], None).things, with(&now, None).many), ([Some(Work::Read), Some(Work::Run), None], 4));
        assert_eq!((with(&now[..1], Some(5.0)).things, with(&now[..1], Some(5.0)).at_it), ([Some(Work::Run), None, None], 1.0), "his hand stays at the other");
    }

    #[test]
    fn what_is_over_has_its_moment_and_the_rest_goes_on() {
        let now = all(&[Work::Run], 0.0);
        let side = OnTheSide { now: &now, ended: Some((Ended::Failed, 5.0)), ..OnTheSide::default() };
        assert_eq!((side.at(5.5, true).count(), side.at(5.5, true).at_it), (0, 1.0));
        assert!(side.at(5.0 + ENDS, true).at_it < 0.5, "it comes to his hand again");
        assert_eq!(side.at(8.0, true).things[0], Some(Work::Run));
    }
}
