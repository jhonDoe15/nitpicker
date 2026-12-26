//! The command lines a call may run when a helper builds them from its parameters: `git(dir, "init")` calls
//! `run("git", args)`. The calls of the helper in the same file say what the parameters hold.

/// One word of a command line, as the file writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Known(String),
    /// One word or several the file does not spell out.
    Unknown,
    /// What the parameter of this name holds: one word, or a list of them.
    Parameter(String),
    /// What a loop variable holds, one list of words per element of the list it goes over.
    Any(Vec<Vec<Word>>),
}

/// How a language finds the calls of a helper and what they pass.
pub trait Helpers {
    /// A function, or where a call sits.
    type Place: Copy;
    type Call: Copy;
    /// The calls, in the same file, of the function around a place.
    fn calls(&self, place: Self::Place) -> Vec<Self::Call>;
    /// The words a call gives the parameter of the function around `place`.
    fn given(&self, place: Self::Place, call: Self::Call, parameter: &str) -> Vec<Word>;
    fn place(&self, call: Self::Call) -> Self::Place;
}

/// How many helpers deep a parameter is followed.
const DEPTH: usize = 6;
/// How many command lines are put together for one call, so that a file of repeated calls stays cheap to read.
const MOST: usize = 1_000;

fn spelled(words: &[Word]) -> Vec<Option<String>> {
    let text = |word: &Word| match word {
        Word::Known(text) => Some(text.clone()),
        _ => None,
    };
    words.iter().map(text).collect()
}

/// The command lines `words` stand for, one per call of the helper around `place` and per pass of a loop; `None` is a
/// word nothing spells out. A helper called through more than `DEPTH` others gives none.
pub fn alternatives<H: Helpers>(helpers: &H, words: &[Word], place: H::Place) -> Vec<Vec<Option<String>>> {
    let mut followed = Followed {
        helpers,
        left: MOST,
        lines: Vec::new(),
    };
    followed.follow(words, place, DEPTH);
    followed.lines
}

struct Followed<'h, H> {
    helpers: &'h H,
    left: usize,
    lines: Vec<Vec<Option<String>>>,
}

impl<H: Helpers> Followed<'_, H> {
    fn follow(&mut self, words: &[Word], place: H::Place, depth: usize) {
        for words in passes(words) {
            if self.left == 0 {
                return;
            }
            self.left -= 1;
            let open = words.iter().any(|word| matches!(word, Word::Parameter(_)));
            let calls = if open { self.helpers.calls(place) } else { Vec::new() };
            if calls.is_empty() {
                self.lines.push(spelled(&words));
            }
            for call in calls.into_iter().take(if depth > 0 { self.left } else { 0 }) {
                let filled = filled(self.helpers, &words, place, call);
                self.follow(&filled, self.helpers.place(call), depth - 1);
            }
        }
    }
}

/// The words with each loop variable replaced by each of its elements in turn.
fn passes(words: &[Word]) -> Vec<Vec<Word>> {
    let mut lines = vec![Vec::new()];
    for word in words {
        match word {
            Word::Any(elements) if !elements.is_empty() && lines.len() * elements.len() <= MOST => {
                let with = |line: &Vec<Word>, element: &Vec<Word>| [line.as_slice(), element.as_slice()].concat();
                lines = lines
                    .iter()
                    .flat_map(|line| elements.iter().map(move |each| with(line, each)))
                    .collect();
            }
            word => lines.iter_mut().for_each(|line| line.push(word.clone())),
        }
    }
    lines
}

/// The words with the parameters of the helper around `place` replaced by what a call of it passes.
pub fn filled<H: Helpers>(helpers: &H, words: &[Word], place: H::Place, call: H::Call) -> Vec<Word> {
    let fill = |word: &Word| match word {
        Word::Parameter(name) => helpers.given(place, call, name),
        Word::Any(elements) => {
            vec![Word::Any(
                elements
                    .iter()
                    .map(|element| filled(helpers, element, place, call))
                    .collect(),
            )]
        }
        word => vec![word.clone()],
    };
    words.iter().flat_map(fill).collect()
}
