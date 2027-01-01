//! What was written in the field, step by step, for undo and redo: Windows' own field takes back no more than the last.

/// A text, and where the cursor was in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    pub text: Vec<u16>,
    pub cursor: usize,
}

/// What makes one step of several changes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Run {
    /// Never goes on.
    #[default]
    None,
    /// Letter after letter, until another word begins; `true`: the last was a space.
    Types(bool),
    Deletes,
    /// What is dictated changes until it is understood.
    Filled,
}

/// The most steps it keeps.
const MOST: usize = 200;

#[derive(Default)]
pub struct Edits {
    done: Vec<Written>,
    undone: Vec<Written>,
    now: Written,
    run: Run,
}

impl Edits {
    /// Begins with `text`; nothing before it comes back.
    pub fn begin(&mut self, text: Vec<u16>) {
        *self = Edits { now: Written { cursor: text.len(), text }, ..Edits::default() };
    }

    /// The person wrote, and it is this now.
    pub fn wrote(&mut self, now: Written) {
        let run = self.run_of(&now);
        let goes_on = match (self.run, run) {
            (Run::Types(after_space), Run::Types(space)) => now.cursor == self.now.cursor + 1 && (space || !after_space),
            (before, run) => run == Run::Deletes && before == run,
        };
        self.step(now, run, goes_on);
    }

    /// Something else put this there.
    pub fn filled(&mut self, text: Vec<u16>) {
        self.step(Written { cursor: text.len(), text }, Run::Filled, self.run == Run::Filled);
    }

    fn step(&mut self, now: Written, run: Run, goes_on: bool) {
        if now.text == self.now.text {
            return;
        }
        let before = std::mem::replace(&mut self.now, now);
        if !goes_on {
            self.done.push(before);
            if self.done.len() > MOST {
                self.done.remove(0);
            }
        }
        self.undone.clear();
        self.run = run;
    }

    /// Whether `now` is one letter more than before, or one less.
    fn run_of(&self, Written { text, cursor }: &Written) -> Run {
        let before = &self.now.text;
        if text.len() == before.len() + 1 && *cursor > 0 && text[..cursor - 1] == before[..cursor - 1] && text[*cursor..] == before[cursor - 1..] {
            return Run::Types(char::from_u32(u32::from(text[cursor - 1])).is_some_and(char::is_whitespace));
        }
        if text.len() + 1 == before.len() { Run::Deletes } else { Run::None }
    }

    /// As it was a step before.
    pub fn undo(&mut self) -> Option<&Written> {
        let before = self.done.pop()?;
        self.undone.push(std::mem::replace(&mut self.now, before));
        self.run = Run::None;
        Some(&self.now)
    }

    /// The step taken back last, again.
    pub fn redo(&mut self) -> Option<&Written> {
        let after = self.undone.pop()?;
        self.done.push(std::mem::replace(&mut self.now, after));
        self.run = Run::None;
        Some(&self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(edits: &mut Edits, words: &str) {
        for letter in words.encode_utf16() {
            let Written { mut text, cursor } = edits.now.clone();
            text.insert(cursor, letter);
            edits.wrote(Written { text, cursor: cursor + 1 });
        }
    }

    fn text(written: Option<&Written>) -> Option<String> {
        written.map(|written| String::from_utf16(&written.text).unwrap())
    }

    #[test]
    fn a_word_is_a_step_back_and_forth() {
        let mut edits = Edits::default();
        types(&mut edits, "one two three");
        assert_eq!(text(edits.undo()).as_deref(), Some("one two "));
        assert_eq!(text(edits.undo()).as_deref(), Some("one "));
        assert_eq!(text(edits.redo()).as_deref(), Some("one two "));
        types(&mut edits, "more");
        assert_eq!(text(edits.redo()), None, "what was written since is what counts");
        for left in ["one two ", "one ", ""] {
            assert_eq!(text(edits.undo()).as_deref(), Some(left));
        }
        assert_eq!(text(edits.undo()), None);
    }

    #[test]
    fn what_is_written_elsewhere_is_a_step_of_its_own() {
        let mut edits = Edits::default();
        types(&mut edits, "two");
        edits.wrote(Written { text: "otwo".encode_utf16().collect(), cursor: 1 });
        types(&mut edits, "ne ");
        assert_eq!(text(edits.undo()).as_deref(), Some("two"));
        assert_eq!(text(edits.undo()).as_deref(), Some(""));
    }

    #[test]
    fn what_is_pasted_or_dictated_is_one_step() {
        let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let mut edits = Edits::default();
        types(&mut edits, "Note: ");
        edits.wrote(Written { text: units("Note: a\r\nb"), cursor: 10 });
        for heard in ["buy", "buy milk", "Buy milk."] {
            edits.filled(units(&format!("Note: a\r\nb {heard}")));
        }
        assert_eq!(text(edits.undo()).as_deref(), Some("Note: a\r\nb"));
        assert_eq!(text(edits.undo()).as_deref(), Some("Note: "));
        edits.begin(Vec::new());
        assert_eq!((text(edits.undo()), text(edits.redo())), (None, None));
    }
}
