// SPDX-License-Identifier: GPL-3.0-only
//! The cleanup rules.
//!
//! Pure, deterministic, allocation-light string transforms — the same family of
//! normalization applied to text corpora before training: fold the Unicode
//! punctuation a dictation engine emits down to ASCII, drop the vocalized
//! fillers, repair spacing, and restore sentence casing.
//!
//! Nothing here is a model. Every rule is a rule you can read, and the whole
//! module compiles for the host, so all of it is unit-tested natively.
//!
//! The lists the rules go by are public, and `fillers.json` at the root of the
//! repository is written from them, so another tool can read the same lists
//! instead of keeping a copy that drifts.

use std::ops::Range;

/// Which rules run. Each maps to a `[[options]]` entry in `backend.toml`, read
/// off the `x-voice-option-*` headers the daemon injects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "one switch per rule, mirroring the manifest's options one-for-one;               packing them into flags would break that correspondence for nothing"
)]
pub struct Rules {
    /// Fold Unicode punctuation to ASCII and strip invisibles.
    pub normalize_unicode: bool,
    /// Drop vocalized fillers ("um", "uh", …).
    pub remove_fillers: bool,
    /// Drop filler words where a pause sets them off ("you know,", "I mean,").
    pub remove_filler_words: bool,
    /// Collapse a word or short phrase said twice in a row ("the the" → "the").
    pub dedupe_words: bool,
    /// Repair spacing around punctuation.
    pub fix_punctuation: bool,
    /// Collapse whitespace runs and trim.
    pub collapse_whitespace: bool,
    /// Capitalize sentence starts and the standalone pronoun "i".
    pub sentence_case: bool,
    /// Write the user's vocabulary terms the way they spelled them.
    pub vocabulary_spelling: bool,
}

impl Default for Rules {
    /// Everything on but the filler words. A post-processor the user has
    /// deliberately enabled is asked to clean up; each rule is individually
    /// switchable for the cases where one of them is unwelcome.
    ///
    /// The filler words are off because they are the one rule that removes
    /// words: "you know" and "I mean" are things people also write on purpose,
    /// so that rule is for the user to ask for.
    fn default() -> Self {
        Self {
            normalize_unicode: true,
            remove_fillers: true,
            remove_filler_words: false,
            dedupe_words: true,
            fix_punctuation: true,
            collapse_whitespace: true,
            sentence_case: true,
            vocabulary_spelling: true,
        }
    }
}

/// Vocalized fillers, matched case-insensitively against a token's letters.
///
/// Only sounds a speaker makes while looking for the next word, or instead of
/// one: hesitations ("um", "er") and a hum of agreement ("mhm", "mm-hmm",
/// "uh-huh", whose hyphen [`core_word`] drops). Taking one out never changes
/// what the words around it say.
///
/// Words are not here. "like", "so" and "you know" are fillers in speech and
/// words in sentences, and a list cannot tell which one the speaker meant;
/// [`remove_filler_words`] removes them only where a pause sets them off.
pub const FILLERS: &[&str] = &[
    "um", "umm", "ummm", "uh", "uhh", "uhhh", "uhm", "erm", "er", "ah", "ahh", "eh", "ehh", "hmm",
    "hmmm", "hm", "mhm", "mhmm", "mmhm", "mmhmm", "uhhuh", "mm", "mmm",
];

/// Sounds that are deliberately not in [`FILLERS`], so they stay.
///
/// Each says something: surprise, a laugh, a question, a groan ("Ugh,
/// Mondays."). "oh" also belongs to the words after it: in meetings and
/// earnings calls, taking it out broke "oh no", "oh well", "oh my" or "oh
/// dear" at 13 of the 57 places a speech recognizer wrote it. They are listed
/// so that nobody adds one to the fillers without evidence, and so that a tool
/// that scores transcripts can treat them as optional.
pub const KEPT_SOUNDS: &[&str] = &[
    "oh", "ohh", "ooh", "aha", "huh", "ha", "haha", "hahaha", "heh", "hehe", "aw", "aww", "ugh",
    "ughh", "argh",
];

/// Fillers that are also units, which stay after a number: "25 mm", "100 Ah".
pub const UNITS: &[&str] = &["mm", "ah"];

/// Words that legitimately double in English, exempted from [`dedupe_words`].
///
/// "I had had enough" and "the thing that that broke" are grammatical, and
/// "very, very good", "no, no" and "yeah, yeah" are said twice on purpose.
/// Dictation stutter is far more common than any of them, so the rule stays
/// on by default and carries this exception list rather than being off by
/// default.
///
/// "is" and "was" are not here: all 32 places where a recognizer wrote "is is"
/// or "was was" in meetings and earnings calls were stutters.
pub const LEGITIMATE_DOUBLES: &[&str] = &[
    "had", "that", "no", "very", "really", "much", "many", "more", "far", "long", "way", "too",
    "yes", "yeah", "bye", "blah", "ha",
];

/// Number words. A number said twice is two numbers: "twenty twenty one" is a
/// year and "one one two" a phone number, so [`dedupe_words`] leaves them, as
/// it leaves any token with a figure in it. "oh" is here as the digit.
pub const NUMBER_WORDS: &[&str] = &[
    "zero",
    "oh",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "million",
    "billion",
    "trillion",
];

/// Signs and layout commands a speaker says by name.
///
/// One said twice is two of them: "dash dash verbose" is a command line's
/// `--verbose`, "dot dot slash" a parent folder, "C plus plus" a language,
/// and "new line new line" an empty line. So [`dedupe_words`] leaves a double
/// that is made of these alone. A real stutter, "the dash, dash", then stays
/// too, which costs the reader less than a command that no longer runs.
pub const SPOKEN_SIGNS: &[&str] = &[
    "dash",
    "em dash",
    "en dash",
    "hyphen",
    "minus",
    "minus sign",
    "dot",
    "period",
    "full stop",
    "comma",
    "colon",
    "semicolon",
    "semi colon",
    "question mark",
    "exclamation mark",
    "exclamation point",
    "slash",
    "forward slash",
    "backslash",
    "back slash",
    "star",
    "asterisk",
    "hash",
    "hash sign",
    "hashtag",
    "pound",
    "pound sign",
    "equals",
    "equals sign",
    "equal sign",
    "plus",
    "plus sign",
    "ampersand",
    "at sign",
    "dollar sign",
    "percent sign",
    "less than",
    "greater than",
    "pipe",
    "vertical bar",
    "tilde",
    "caret",
    "underscore",
    "quote",
    "single quote",
    "double quote",
    "open quote",
    "close quote",
    "quotation mark",
    "apostrophe",
    "backtick",
    "back tick",
    "bracket",
    "open bracket",
    "close bracket",
    "left bracket",
    "right bracket",
    "brace",
    "open brace",
    "close brace",
    "left brace",
    "right brace",
    "paren",
    "open paren",
    "close paren",
    "left paren",
    "right paren",
    "parenthesis",
    "open parenthesis",
    "close parenthesis",
    "space",
    "tab",
    "enter",
    "new line",
    "newline",
    "next line",
    "line break",
    "blank line",
    "empty line",
    "new paragraph",
    "next paragraph",
];

/// The longest phrase [`dedupe_words`] collapses when it is said twice.
const MAX_REPEAT: usize = 4;

/// Run the enabled rules over `text`, in the order they have to run in.
///
/// `vocabulary` is the user's: terms spelled the way they want them, from
/// their dictation context. The token rules never cut a term out of it, and
/// [`respell_vocabulary`] writes terms in the user's spelling.
///
/// Order matters and is not configurable: Unicode folding first so later rules
/// see ASCII punctuation; token rules next while whitespace still separates
/// tokens; spacing repair after, since removing a token can strand a comma;
/// whitespace collapse after that, to absorb what the earlier rules left;
/// casing after that, so it sees final sentence boundaries; and the user's
/// spellings last, so "iPhone" survives starting a sentence.
///
/// The token rules have an order of their own: filler words first, while the
/// commas around them are still where the engine put them; filler sounds
/// next; stutters last, since removing "you know" from "I, you know, I think"
/// is what brings the two halves of a stutter together.
#[must_use]
pub fn clean(text: &str, rules: &Rules, vocabulary: &[String]) -> String {
    let mut out = text.to_string();
    if rules.normalize_unicode {
        out = normalize_unicode(&out);
    }
    if rules.remove_filler_words || rules.remove_fillers || rules.dedupe_words {
        // With spacing repair on, a mark that stands alone ("you know , today")
        // is read with the word before it, where that rule will put it anyway.
        let mut tokens = tokenize(&out, rules.fix_punctuation);
        cut(&mut tokens, *rules, vocabulary);
        out = join(&tokens);
    }
    if rules.fix_punctuation {
        out = fix_punctuation(&out);
    }
    if rules.collapse_whitespace {
        out = collapse_whitespace(&out);
    }
    if rules.sentence_case {
        out = sentence_case(&out);
    }
    if rules.vocabulary_spelling {
        out = respell_vocabulary(&out, vocabulary);
    }
    out
}

/// What a token rule took out of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    /// A vocalized filler, by [`remove_fillers`].
    Sound,
    /// A filler word, by [`remove_filler_words`].
    Word,
    /// The second copy of a word or phrase said twice, by [`dedupe_words`].
    Repeat,
}

/// What the enabled token rules take out of `text`: one entry per
/// whitespace-separated token, `None` where the token stays.
///
/// For a caller that needs the places and not the cleaned text, such as a
/// tool that lines a transcript up with something else. The text is read as
/// it is given: nothing is folded or repaired first.
#[must_use]
pub fn cuts(text: &str, rules: &Rules, vocabulary: &[String]) -> Vec<Option<Cut>> {
    let mut tokens = tokenize(text, false);
    cut(&mut tokens, *rules, vocabulary);
    tokens.iter().map(|token| token.cut).collect()
}

/// Run the enabled token rules over `tokens`, in their order, until none of
/// them finds anything more.
///
/// One rule's cut can be another's chance: in "fine, like, good, um." the
/// filler sound takes its full stop back to "good", and "like" no longer
/// stands before a list. Going round again is what makes cleaning a text
/// twice the same as cleaning it once.
fn cut(tokens: &mut [Token], rules: Rules, vocabulary: &[String]) {
    let cut_so_far = |tokens: &[Token]| tokens.iter().filter(|token| token.cut.is_some()).count();
    loop {
        let before = cut_so_far(tokens);
        if rules.remove_filler_words {
            cut_filler_words(tokens, vocabulary, rules.remove_fillers);
        }
        if rules.remove_fillers {
            cut_sounds(tokens, vocabulary);
        }
        if rules.dedupe_words {
            cut_repeats(tokens, vocabulary);
        }
        if cut_so_far(tokens) == before {
            break;
        }
    }
}

/// Fold the Unicode punctuation dictation engines emit down to ASCII, and drop
/// invisible characters outright.
///
/// Smart quotes and dashes are what make otherwise-identical transcripts
/// compare unequal; zero-width characters and stray control bytes are invisible
/// and survive every other rule.
#[must_use]
pub fn normalize_unicode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            // Single quotes / apostrophes.
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{2032}' => out.push('\''),
            // Double quotes.
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' | '\u{2033}' => out.push('"'),
            // Dashes: en, em, figure, minus, non-breaking hyphen.
            '\u{2010}'..='\u{2015}' | '\u{2212}' => out.push('-'),
            // Ellipsis, spelled out so the spacing rules can see the dots.
            '\u{2026}' => out.push_str("..."),
            // Non-breaking and typographic spaces.
            '\u{00A0}' | '\u{2007}' | '\u{2009}' | '\u{202F}' | '\u{205F}' => out.push(' '),
            // Zero-width characters and the BOM: invisible, so they are dropped
            // rather than folded to anything.
            '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}' => {}
            // Other C0/C1 controls, except the whitespace the collapse rule
            // handles.
            c if c.is_control() && !matches!(c, '\n' | '\r' | '\t') => {}
            c => out.push(c),
        }
    }
    out
}

/// The letters of a token, lowercased, with surrounding punctuation removed.
///
/// The apostrophe stays so "don't" survives as one word; everything else that
/// is not alphanumeric is stripped, which is what turns "um," into "um".
fn core_word(token: &str) -> String {
    token
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .flat_map(char::to_lowercase)
        .collect()
}

/// One whitespace-separated piece of the text, as the token rules see it.
struct Token {
    /// The piece as written, punctuation and all. A rule may move a mark
    /// onto it from a neighbour it cuts.
    text: String,
    /// Its letters, by [`core_word`].
    core: String,
    /// Which rule took it out, if one did.
    cut: Option<Cut>,
}

/// Split `text` into tokens. With `attach`, a mark that stands alone ("you
/// know , today") joins the word before it, the way [`fix_punctuation`] would
/// write it, so the rules see the pause.
fn tokenize(text: &str, attach: bool) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    for piece in text.split_whitespace() {
        if attach
            && piece
                .chars()
                .all(|c| matches!(c, ',' | ';' | ':' | '.' | '!' | '?'))
            && let Some(last) = tokens.last_mut()
        {
            last.text.push_str(piece);
            continue;
        }
        tokens.push(Token {
            text: piece.to_string(),
            core: core_word(piece),
            cut: None,
        });
    }
    tokens
}

/// The tokens no rule has cut, joined by single spaces.
fn join(tokens: &[Token]) -> String {
    let mut out = String::new();
    for token in tokens.iter().filter(|token| token.cut.is_none()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&token.text);
    }
    out
}

/// Where the user's vocabulary terms occur among `cores`, as ranges.
///
/// Words are compared the way the token rules see them, through [`core_word`],
/// so neither case nor the punctuation stuck to a token hides a term.
fn term_spans(cores: &[&str], vocabulary: &[String]) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    for term in vocabulary {
        let words: Vec<String> = term.split_whitespace().map(core_word).collect();
        // A term with nothing a token rule could match, "" or "--", names no
        // words to keep.
        if words.is_empty() || words.iter().any(String::is_empty) {
            continue;
        }
        for (start, window) in cores.windows(words.len()).enumerate() {
            if window.iter().copied().eq(words.iter().map(String::as_str)) {
                spans.push(start..start + words.len());
            }
        }
    }
    spans
}

/// The tokens still standing, as indexes into `tokens`, and where the user's
/// terms lie among them, as ranges of positions in that list.
fn standing(tokens: &[Token], vocabulary: &[String]) -> (Vec<usize>, Vec<Range<usize>>) {
    let live: Vec<usize> = (0..tokens.len())
        .filter(|&at| tokens[at].cut.is_none())
        .collect();
    let cores: Vec<&str> = live.iter().map(|&at| tokens[at].core.as_str()).collect();
    let spans = term_spans(&cores, vocabulary);
    (live, spans)
}

/// What a speaker does between two words, as far as the text shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Break {
    /// Nothing: the words run on.
    None,
    /// A comma, semicolon, colon, dash or ellipsis.
    Pause,
    /// A full stop or exclamation mark.
    Stop,
    /// A question mark.
    Question,
    /// The start or the end of the text.
    Edge,
}

/// The punctuation a token carries after its last letter or figure.
fn tail_of(token: &str) -> &str {
    let end = token
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric())
        .map_or(0, |(at, c)| at + c.len_utf8());
    &token[end..]
}

/// The break after a token. An ellipsis is a pause the speaker made, not the
/// end of a sentence.
fn break_after(token: &str) -> Break {
    let tail = tail_of(token);
    if tail.contains("...") || tail.contains('\u{2026}') {
        Break::Pause
    } else if tail.contains('?') {
        Break::Question
    } else if tail.contains(['.', '!']) {
        Break::Stop
    } else if tail.contains([',', ';', ':', '-', '\u{2013}', '\u{2014}']) {
        Break::Pause
    } else {
        Break::None
    }
}

/// Whether a token ends its sentence.
fn ends_sentence(token: &str) -> bool {
    matches!(break_after(token), Break::Stop | Break::Question)
}

/// Give a cut token's sentence-ending `mark` to the token before it, so that
/// "that is all, um. Next" keeps the full stop that ended the sentence. The
/// comma that led up to the cut token goes: "all,." is not a sentence end.
fn hand_back(before: &mut String, mark: char) {
    if ends_sentence(before) || before.ends_with(['.', '\u{2026}']) {
        return;
    }
    drop_pause(before);
    before.push(mark);
}

/// Take the pause mark off the end of a token that no longer leads up to
/// anything.
fn drop_pause(token: &mut String) {
    let kept = token
        .trim_end_matches([',', ';', ':', '-', '\u{2013}', '\u{2014}'])
        .len();
    if kept > 0 {
        token.truncate(kept);
    }
}

/// Whether a token's first letter or figure is a capital letter.
fn starts_upper(token: &str) -> bool {
    token
        .chars()
        .find(|c| c.is_alphanumeric())
        .is_some_and(char::is_uppercase)
}

/// Capitalize a token that now starts a sentence. A token with a capital
/// anywhere is left as written ("iPhone"), and so is one that starts with a
/// figure.
fn capitalize(token: &mut String) {
    if token.chars().any(char::is_uppercase) {
        return;
    }
    let Some((at, first)) = token.char_indices().find(|(_, c)| c.is_alphanumeric()) else {
        return;
    };
    if first.is_lowercase() {
        let upper: String = first.to_uppercase().collect();
        token.replace_range(at..at + first.len_utf8(), &upper);
    }
}

/// Whether a word is a number: a number word, or anything with a figure.
fn is_number(core: &str) -> bool {
    core.chars().any(|c| c.is_ascii_digit()) || NUMBER_WORDS.contains(&core)
}

// ── filler words ────────────────────────────────────────────────────────────

/// Where a filler word has to stand to be taken for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A break before it and a break after it: "it's, you know, hard".
    SetOff,
    /// A break before it and a pause after it: "I mean, it's hard".
    BeforePause,
    /// As [`Place::BeforePause`], unless what follows reads as the next item
    /// of a list: "like, comment, and subscribe".
    BeforePauseNoList,
    /// The first word of a sentence, with a pause after it.
    OpensSentence,
    /// The first word of the text, with a pause after it.
    OpensText,
    /// The first words of the text, pause or not.
    OpensTextBare,
}

/// The filler words, each with the place it has to stand in.
///
/// Every one of them is also a real word or phrase ("I like it", "you know the
/// answer", "so that"), so none is removed by its spelling alone. What tells
/// the filler from the word is the pause around it, which the speech
/// recognizer writes as a comma: a speaker who says "it's, you know, hard"
/// pauses where one who says "you know the answer" does not.
///
/// Measured on 15,075 transcripts of meetings and earnings calls by three
/// speech recognizers, against a language model's marks on what people typed
/// for the same speech, and against a reading of 200 places. Left out, each
/// for a measured reason: "so" without a pause after it (a consequence at 13
/// of 35 places read), "well" and "okay" alone (they answer somebody), "kind
/// of" and "sort of" (hedges that change what is claimed), "actually"
/// (announces a correction), and "honestly" and "literally" (three places in
/// all, too few to measure).
pub const FILLER_WORDS: &[(&[&str], Place)] = &[
    (&["you", "know"], Place::SetOff),
    (&["i", "mean"], Place::BeforePause),
    (&["like"], Place::BeforePauseNoList),
    (&["basically"], Place::OpensSentence),
    (&["okay", "so"], Place::OpensTextBare),
    (&["ok", "so"], Place::OpensTextBare),
    (&["so"], Place::OpensText),
];

/// Characters that mark a token as quoted or bracketed. What somebody else
/// said stays as they said it.
const QUOTE_MARKS: &[char] = &[
    '"', '`', '(', ')', '[', ']', '{', '}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}',
    '\u{00AB}', '\u{00BB}',
];

/// Whether a token carries a quotation mark or a bracket.
fn quoted(token: &str) -> bool {
    let bare = token.trim_end_matches([',', ';', ':', '.', '!', '?']);
    token.contains(QUOTE_MARKS) || bare.starts_with('\'') || bare.ends_with('\'')
}

/// A token as the filler-word rule sees it.
struct Seen<'a> {
    core: &'a str,
    after: Break,
    /// A vocalized filler: looked through, since it is not a word.
    sound: bool,
    /// Part of one of the user's terms, or quoted: never part of a filler.
    fixed: bool,
}

impl Seen<'_> {
    fn is_word(&self) -> bool {
        !self.core.is_empty() && !self.sound
    }
}

/// One filler found: the tokens from `first` to `last`, and whether it opened
/// a sentence.
struct Found {
    first: usize,
    last: usize,
    opens: bool,
}

/// The break before the token at `at`, looking through tokens already taken
/// out and through filler sounds. Their punctuation counts: in "Um, so, I
/// think", "so" opens the text.
fn break_before(seen: &[Seen], gone: &[bool], at: usize) -> Break {
    let mut best = Break::None;
    for before in (0..at).rev() {
        match seen[before].after {
            Break::Stop | Break::Question => return Break::Stop,
            Break::Pause => best = Break::Pause,
            Break::None | Break::Edge => {}
        }
        if seen[before].is_word() && !gone[before] {
            return best;
        }
    }
    Break::Edge
}

/// Where the phrase `words` ends if it starts at `at`, said once or several
/// times in a row ("you know, you know,"). A pause may part "okay, so"; no
/// other phrase has a mark inside it.
fn phrase_end(seen: &[Seen], at: usize, words: &[&str], place: Place) -> Option<usize> {
    let mut last = None;
    let mut start = at;
    while let Some(tokens) = seen.get(start..start + words.len()) {
        let inside = &tokens[..words.len() - 1];
        let matches = tokens
            .iter()
            .zip(words)
            .all(|(token, word)| token.core == *word && !token.fixed);
        let parted = inside.iter().any(|token| match token.after {
            Break::None => false,
            Break::Pause => place != Place::OpensTextBare,
            Break::Stop | Break::Question | Break::Edge => true,
        });
        if !matches || parted {
            break;
        }
        let end = start + words.len() - 1;
        last = Some(end);
        if matches!(seen[end].after, Break::Stop | Break::Question) {
            break;
        }
        start = end + 1;
    }
    last
}

/// Find the filler words among `seen`.
///
/// A text that would have no word left keeps them all: "You know." is an
/// answer, not a filler.
fn find_filler_words(seen: &[Seen]) -> Vec<Found> {
    let mut gone = vec![false; seen.len()];
    let mut found = Vec::new();
    let mut at = 0;
    while at < seen.len() {
        let hit = FILLER_WORDS.iter().find_map(|&(words, place)| {
            let last = phrase_end(seen, at, words, place)?;
            let left = break_before(seen, &gone, at);
            let next = (last + 1..seen.len()).find(|&after| seen[after].is_word());
            let right = match seen[last].after {
                Break::None if next.is_none() => Break::Edge,
                after => after,
            };
            let set_off = left != Break::None;
            let opens = matches!(left, Break::Edge | Break::Stop);
            let fits = match place {
                Place::SetOff => {
                    set_off && matches!(right, Break::Pause | Break::Stop | Break::Edge)
                }
                Place::BeforePause => set_off && right == Break::Pause,
                Place::BeforePauseNoList => {
                    let in_list = next.is_some_and(|after| {
                        matches!(seen[after].core, "and" | "or")
                            || after == last + 1 && seen[after].after == Break::Pause
                    });
                    set_off && right == Break::Pause && !in_list
                }
                Place::OpensSentence => opens && right == Break::Pause,
                Place::OpensText => left == Break::Edge && right == Break::Pause && next.is_some(),
                Place::OpensTextBare => {
                    left == Break::Edge
                        && matches!(right, Break::None | Break::Pause)
                        && next.is_some()
                }
            };
            fits.then_some(Found {
                first: at,
                last,
                opens,
            })
        });
        match hit {
            Some(hit) => {
                gone[hit.first..=hit.last].fill(true);
                at = hit.last + 1;
                found.push(hit);
            }
            None => at += 1,
        }
    }
    let word_left = seen
        .iter()
        .zip(&gone)
        .any(|(token, gone)| token.is_word() && !gone);
    if !word_left {
        found.clear();
    }
    found
}

/// Mark the filler words in `tokens` as cut, and mend what they leave.
///
/// `sounds_go` says that the filler sounds are removed next, so a capital
/// handed on must skip them: "So, um, the plan" is to read "The plan".
fn cut_filler_words(tokens: &mut [Token], vocabulary: &[String], sounds_go: bool) {
    // Round again after every find: a filler that goes can leave the one
    // before it standing where a filler stands.
    loop {
        let (live, spans) = standing(tokens, vocabulary);
        let found = {
            let seen: Vec<Seen> = live
                .iter()
                .enumerate()
                .map(|(position, &at)| {
                    let in_term = spans.iter().any(|span| span.contains(&position));
                    let token = &tokens[at];
                    Seen {
                        core: &token.core,
                        after: break_after(&token.text),
                        sound: !in_term && FILLERS.contains(&token.core.as_str()),
                        fixed: in_term || quoted(&token.text),
                    }
                })
                .collect();
            find_filler_words(&seen)
        };
        if found.is_empty() {
            break;
        }
        for filler in &found {
            for &at in &live[filler.first..=filler.last] {
                tokens[at].cut = Some(Cut::Word);
            }
        }
        for filler in found {
            let (first, last) = (live[filler.first], live[filler.last]);
            let before = (0..first).rev().find(|&at| tokens[at].cut.is_none());
            let after = (last + 1..tokens.len()).find(|&at| tokens[at].cut.is_none());
            let mark = tail_of(&tokens[last].text)
                .chars()
                .rev()
                .find(|c| matches!(c, '.' | '!' | '?'));
            if let Some(before) = before {
                match (ends_sentence(&tokens[last].text), mark) {
                    // "It's hard, you know." keeps its full stop.
                    (true, Some(mark)) => hand_back(&mut tokens[before].text, mark),
                    // "It's hard, you know" ends with nothing to lead up to.
                    _ if after.is_none() => drop_pause(&mut tokens[before].text),
                    _ => {}
                }
            }
            // "So, the plan" leaves "The plan".
            let next = (last + 1..tokens.len()).find(|&at| {
                let token = &tokens[at];
                let sound = sounds_go && FILLERS.contains(&token.core.as_str());
                token.cut.is_none() && !token.core.is_empty() && !sound
            });
            if filler.opens
                && starts_upper(&tokens[first].text)
                && let Some(next) = next
            {
                capitalize(&mut tokens[next].text);
            }
        }
    }
}

/// Drop filler words where a pause sets them off: "you know", "I mean",
/// "like", "basically" opening a sentence, and "so" or "okay so" opening the
/// text. See [`FILLER_WORDS`] for the place each one has to stand in.
///
/// Where the same words are real words they have no pause around them and
/// stay: "I like it", "you know the answer", "so that we can ship". Without
/// punctuation there is nothing to go by, so in a transcript that has none
/// only "okay so" at the very start is removed.
///
/// A filler inside one of the user's `vocabulary` terms stays, and so does
/// one inside quotation marks.
#[must_use]
pub fn remove_filler_words(text: &str, vocabulary: &[String]) -> String {
    let mut tokens = tokenize(text, false);
    cut_filler_words(&mut tokens, vocabulary, false);
    join(&tokens)
}

// ── filler sounds ───────────────────────────────────────────────────────────

/// Whether a token is written in capitals, as an acronym is.
fn shouts(token: &str) -> bool {
    let mut letters = token.chars().filter(|c| c.is_alphabetic());
    let (Some(first), Some(second)) = (letters.next(), letters.next()) else {
        return false;
    };
    first.is_uppercase() && second.is_uppercase() && letters.all(char::is_uppercase)
}

/// Mark the vocalized fillers in `tokens` as cut.
fn cut_sounds(tokens: &mut [Token], vocabulary: &[String]) {
    let (live, spans) = standing(tokens, vocabulary);
    // In a transcript written all in capitals, capitals say nothing.
    let mixed_case = tokens
        .iter()
        .any(|token| token.text.chars().any(char::is_lowercase));
    for (position, &at) in live.iter().enumerate() {
        if spans.iter().any(|span| span.contains(&position)) {
            continue;
        }
        let before = position.checked_sub(1).map(|position| live[position]);
        let core = tokens[at].core.as_str();
        // "uh huh" is "uh-huh" in two tokens: the second goes with the first.
        let second_half = core == "huh"
            && before.is_some_and(|before| {
                tokens[before].cut == Some(Cut::Sound)
                    && tokens[before].core == "uh"
                    && !ends_sentence(&tokens[before].text)
            });
        if !FILLERS.contains(&core) && !second_half {
            continue;
        }
        // "25 mm" is a length and "100 Ah" a battery.
        let unit = UNITS.contains(&core)
            && before.is_some_and(|before| {
                tokens[before].cut.is_none()
                    && is_number(&tokens[before].core)
                    && break_after(&tokens[before].text) == Break::None
            });
        // "ER" is a hospital ward and "HMM" a kind of model.
        let acronym = mixed_case && shouts(&tokens[at].text);
        if unit || acronym {
            continue;
        }
        tokens[at].cut = Some(Cut::Sound);
        let Some(before) = (0..at).rev().find(|&before| tokens[before].cut.is_none()) else {
            continue;
        };
        let tail = tail_of(&tokens[at].text).to_string();
        if tail.contains("...") || tail.contains('\u{2026}') {
            // The pause the speaker made stays a pause.
            if tail_of(&tokens[before].text).is_empty() {
                let dots = if tail.contains('\u{2026}') {
                    "\u{2026}"
                } else {
                    "..."
                };
                tokens[before].text.push_str(dots);
            }
        } else if let Some(mark) = tail.chars().rev().find(|c| matches!(c, '.' | '!' | '?')) {
            hand_back(&mut tokens[before].text, mark);
        }
    }
}

/// Drop tokens that are nothing but a vocalized filler.
///
/// A dropped token's sentence-ending punctuation moves onto the previous word,
/// so "I think, um. We should" does not lose the full stop that ended the
/// sentence.
///
/// A token inside one of the user's `vocabulary` terms stays, filler or not:
/// "Ah" in "Ah Puch" is a name the user said. So does a unit after a number
/// ("25 mm"), and a word in capitals where the rest is not ("the ER").
#[must_use]
pub fn remove_fillers(text: &str, vocabulary: &[String]) -> String {
    let mut tokens = tokenize(text, false);
    cut_sounds(&mut tokens, vocabulary);
    join(&tokens)
}

// ── stutters ────────────────────────────────────────────────────────────────

/// Whether `words` are nothing but [`SPOKEN_SIGNS`], one after the other:
/// "dash", "new line", "dot dot slash".
fn only_signs(words: &[&str]) -> bool {
    words.is_empty()
        || SPOKEN_SIGNS.iter().any(|sign| {
            let mut rest = words.iter();
            sign.split(' ').all(|part| rest.next() == Some(&part)) && only_signs(rest.as_slice())
        })
}

/// Whether the `len` tokens at `at` in `live` are said again right after, as
/// a stutter and not on purpose.
fn stutters(
    tokens: &[Token],
    live: &[usize],
    spans: &[Range<usize>],
    at: usize,
    len: usize,
) -> bool {
    let Some(both) = live.get(at..at + 2 * len) else {
        return false;
    };
    let (first, second) = both.split_at(len);
    let core = |at: &usize| tokens[*at].core.as_str();
    if first.iter().map(core).ne(second.iter().map(core))
        || first.iter().any(|at| core(at).is_empty())
    {
        return false;
    }
    if len == 1 {
        let word = core(&first[0]);
        let mut letters = word.chars();
        // A letter said twice is spelling: "L L O Y D".
        let letter = matches!((letters.next(), letters.next()), (Some(only), None) if only.is_alphabetic())
            && !matches!(word, "a" | "i");
        if LEGITIMATE_DOUBLES.contains(&word) || is_number(word) || letter {
            return false;
        }
    } else if first.iter().all(|at| core(at) == core(&first[0]))
        || first.iter().all(|at| is_number(core(at)))
    {
        // One word four times over is the word's own affair ("no, no, no,
        // no"), and "one two one two" is a count.
        return false;
    }
    // "dash dash" is "--", and "new line new line" an empty line.
    if only_signs(&first.iter().map(core).collect::<Vec<_>>()) {
        return false;
    }
    // "What am I? I don't know." is two sentences.
    let two_sentences = first
        .iter()
        .chain(&second[..len - 1])
        .any(|&at| ends_sentence(&tokens[at].text));
    // A double inside one of the user's terms is said on purpose.
    let in_term = spans
        .iter()
        .any(|span| span.start < at + len && at + len < span.end);
    !two_sentences && !in_term
}

/// Whether a token was broken off: it ends in a hyphen or a dash.
fn broken_off(token: &str) -> bool {
    token.ends_with(['-', '\u{2013}', '\u{2014}'])
}

/// Hand what the first token of a broken-off copy opened with to the same
/// token of the copy that stays: its opening quotation mark or bracket, and
/// its capital where it `opens` the sentence.
fn hand_on(from: &str, to: &mut String, opens: bool) {
    if opens && starts_upper(from) {
        capitalize(to);
    }
    let opening = from.find(char::is_alphanumeric).unwrap_or(0);
    if to.starts_with(char::is_alphanumeric) {
        to.insert_str(0, &from[..opening]);
    }
}

/// Mark one copy of each stutter in `tokens` as cut: the second, unless the
/// first is the one that was broken off.
fn cut_repeats(tokens: &mut [Token], vocabulary: &[String]) {
    let (mut live, mut spans) = standing(tokens, vocabulary);
    let mut at = 0;
    while at < live.len() {
        let Some(len) = (1..=MAX_REPEAT)
            .rev()
            .find(|&len| stutters(tokens, &live, &spans, at, len))
        else {
            at += 1;
            continue;
        };
        let (first, second) = live[at..at + 2 * len].split_at(len);
        // "on- on the first" and "in the- in the morning": the copy the
        // speaker finished is the one that stays.
        let broken = |copy: &[usize], other: &[usize]| {
            copy.iter()
                .zip(other)
                .any(|(&a, &b)| broken_off(&tokens[a].text) && !broken_off(&tokens[b].text))
        };
        let (first_broken, second_broken) = (broken(first, second), broken(second, first));
        if first_broken && !second_broken {
            let opens = at == 0 || ends_sentence(&tokens[live[at - 1]].text);
            let from = tokens[first[0]].text.clone();
            hand_on(&from, &mut tokens[second[0]].text, opens);
            for &gone in first {
                tokens[gone].cut = Some(Cut::Repeat);
            }
        } else {
            for &gone in second {
                tokens[gone].cut = Some(Cut::Repeat);
            }
            // What follows the stutter follows the second copy, so its
            // punctuation is the one that stays: "I, I think" is "I think".
            // Not the hyphen of a second copy that was broken off.
            if first_broken || !second_broken {
                let (kept, gone) = (first[len - 1], second[len - 1]);
                let tail = tail_of(&tokens[gone].text).to_string();
                let body = tokens[kept].text.len() - tail_of(&tokens[kept].text).len();
                tokens[kept].text.truncate(body);
                tokens[kept].text.push_str(&tail);
            }
        }
        // The cut may have brought an earlier stutter together: "a b b a b".
        (live, spans) = standing(tokens, vocabulary);
        at = at.saturating_sub(2 * MAX_REPEAT);
    }
}

/// Collapse a word, or a phrase of up to four words, said twice in a row.
///
/// The first copy stays, with the punctuation of the second, since what
/// follows the stutter follows the second copy: "the the," is "the,". Where
/// the first copy was broken off, the second stays: "on- on the first" is
/// "on the first".
///
/// Kept as said: the words in [`LEGITIMATE_DOUBLES`], numbers ("twenty twenty
/// one"), a letter said twice, the signs and commands in [`SPOKEN_SIGNS`]
/// ("dash dash", "new line new line"), and a word that ends one sentence and
/// starts the next ("What am I? I don't know.").
///
/// A double inside one of the user's `vocabulary` terms is said on purpose,
/// "Bora Bora", and stays. A term does not protect its own stutter: with
/// "Rust" in the vocabulary, "Rust Rust" is still one word too many.
#[must_use]
pub fn dedupe_words(text: &str, vocabulary: &[String]) -> String {
    let mut tokens = tokenize(text, false);
    cut_repeats(&mut tokens, vocabulary);
    join(&tokens)
}

/// Repair spacing around punctuation, and collapse punctuation pile-ups.
///
/// Removing a filler can stranded a comma against the preceding space ("I think
/// , we should"); dictation also emits doubled commas and runs of dots.
#[must_use]
pub fn fix_punctuation(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out: String = String::with_capacity(text.len());
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        // A run of the same mark collapses: `,,` → `,`, and two or more dots
        // become an ellipsis (which is what the speaker's pause meant).
        if matches!(ch, ',' | ';' | ':' | '.' | '!' | '?') {
            let mut run = 1;
            while i + run < chars.len() && chars[i + run] == ch {
                run += 1;
            }
            // Drop any space sitting between the previous word and this mark.
            while out.ends_with(' ') {
                out.pop();
            }
            if ch == '.' && run >= 2 {
                out.push_str("...");
            } else {
                out.push(ch);
            }
            i += run;
            // "3.5", "1,000" and "10:30": a mark between two figures is part
            // of the number.
            let in_number = run == 1
                && matches!(ch, '.' | ',' | ':')
                && i >= 2
                && chars[i - 2].is_ascii_digit()
                && chars.get(i).is_some_and(char::is_ascii_digit);
            // Exactly one space after the mark when a word follows it.
            if let Some(next) = chars.get(i)
                && !in_number
                && !next.is_whitespace()
                && !matches!(
                    next,
                    ',' | ';' | ':' | '.' | '!' | '?' | ')' | ']' | '"' | '\''
                )
            {
                out.push(' ');
            }
            continue;
        }

        // No space inside brackets: "( like this )" → "(like this)".
        if matches!(ch, ')' | ']') {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push(ch);
            i += 1;
            continue;
        }
        if matches!(ch, '(' | '[') {
            out.push(ch);
            i += 1;
            while matches!(chars.get(i), Some(c) if c.is_whitespace()) {
                i += 1;
            }
            continue;
        }

        out.push(ch);
        i += 1;
    }
    out
}

/// Collapse every whitespace run to a single space and trim the ends.
#[must_use]
pub fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Capitalize the first letter of each sentence, and the standalone pronoun
/// "i".
///
/// Only the sentence-initial letter is touched: a transcript's other casing is
/// the engine's, and a rule that recased more would mangle names and acronyms.
#[must_use]
pub fn sentence_case(text: &str) -> String {
    let cased = capitalize_sentences(text);
    capitalize_lone_i(&cased)
}

fn capitalize_sentences(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at_sentence_start = true;
    for (i, &ch) in chars.iter().enumerate() {
        if at_sentence_start && ch.is_alphabetic() {
            out.extend(ch.to_uppercase());
            at_sentence_start = false;
            continue;
        }
        out.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            // A terminator ends a sentence only when whitespace (or nothing)
            // follows it. The dot inside "i.e." or "3.5" binds to what comes
            // next, and treating it as a boundary would recase the abbreviation
            // into "i.E." and the decimal into something equally wrong.
            at_sentence_start = chars.get(i + 1).is_none_or(|c| c.is_whitespace());
        }
    }
    out
}

/// `i` → `I`, but only as a whole word — "i think" becomes "I think" while
/// "i.e." and "iPhone" are left alone.
fn capitalize_lone_i(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for token in text.split(' ') {
        if token == "i" || token.starts_with("i'") {
            let mut fixed = String::from("I");
            fixed.push_str(&token[1..]);
            out.push(fixed);
        } else {
            out.push(token.to_string());
        }
    }
    out.join(" ")
}

/// Write the user's vocabulary terms the way they spelled them, where the
/// text has them in other letter case: "iphone" becomes "iPhone".
///
/// Only the case of letters already there changes, so no word is added,
/// dropped or swapped. A term matches whole words only, and the words of a
/// term may be separated by any whitespace. Only a term whose spelling could
/// not be an ordinary word's is applied; see [`carries_spelling`].
#[must_use]
pub fn respell_vocabulary(text: &str, vocabulary: &[String]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for term in vocabulary.iter().filter(|term| carries_spelling(term)) {
        let words: Vec<Vec<char>> = term
            .split_whitespace()
            .map(|word| word.chars().collect())
            .collect();
        let mut at = 0;
        while at < chars.len() {
            match match_term(&chars, at, &words) {
                Some((spelled, end)) => {
                    for (i, ch) in spelled {
                        chars[i] = ch;
                    }
                    at = end;
                }
                None => at += 1,
            }
        }
    }
    chars.into_iter().collect()
}

/// Whether the text should be brought round to a term's spelling.
///
/// Yes for a term of several words with a capital in it ("Super Voice"), and
/// for a word with a capital past its first letter and a lowercase letter
/// somewhere ("iPhone", "GitHub", "macOS"). No for a single word that is all
/// capitals, all lowercase or merely capitalized: "IT", "rebase" and "Go" are
/// ordinary words too, and applying them would recase every "it", every
/// "Rebase" starting a sentence and every "go".
fn carries_spelling(term: &str) -> bool {
    match term.split_whitespace().collect::<Vec<_>>().as_slice() {
        [] => false,
        [word] => {
            word.chars().skip(1).any(char::is_uppercase) && word.chars().any(char::is_lowercase)
        }
        _ => term.chars().any(char::is_uppercase),
    }
}

/// Match `words` at `start` in `chars`, ignoring case. Returns each matched
/// position with the letter the term spells there, and where the match ends.
fn match_term(
    chars: &[char],
    start: usize,
    words: &[Vec<char>],
) -> Option<(Vec<(usize, char)>, usize)> {
    if start > 0 && chars[start - 1].is_alphanumeric() {
        return None;
    }
    let mut at = start;
    let mut spelled = Vec::new();
    for (k, word) in words.iter().enumerate() {
        if k > 0 {
            let gap = at;
            while chars.get(at).is_some_and(|c| c.is_whitespace()) {
                at += 1;
            }
            if at == gap {
                return None;
            }
        }
        for &want in word {
            let have = *chars.get(at)?;
            if have != want && !have.to_lowercase().eq(want.to_lowercase()) {
                return None;
            }
            spelled.push((at, want));
            at += 1;
        }
    }
    if chars.get(at).is_some_and(|c| c.is_alphanumeric()) {
        return None;
    }
    Some((spelled, at))
}

#[cfg(test)]
mod tests {
    use super::{
        Cut, FILLERS, KEPT_SOUNDS, Rules, SPOKEN_SIGNS, clean, collapse_whitespace, core_word,
        cuts, dedupe_words, fix_punctuation, normalize_unicode, remove_filler_words,
        remove_fillers, respell_vocabulary, sentence_case,
    };

    fn vocabulary(terms: &[&str]) -> Vec<String> {
        terms.iter().map(ToString::to_string).collect()
    }

    // ── unicode ────────────────────────────────────────────────────────────

    #[test]
    fn smart_punctuation_folds_to_ascii() {
        assert_eq!(
            normalize_unicode("\u{201C}don\u{2019}t\u{201D} \u{2014} really\u{2026}"),
            "\"don't\" - really..."
        );
    }

    /// Invisible characters survive every other rule, so they are dropped here
    /// or not at all.
    #[test]
    fn invisible_characters_are_dropped() {
        assert_eq!(
            normalize_unicode("he\u{200B}llo\u{FEFF} wor\u{200D}ld"),
            "hello world"
        );
        assert_eq!(normalize_unicode("a\u{0007}b"), "ab");
    }

    /// A non-breaking space is a space, not an invisible: folding it to one is
    /// what lets the whitespace rule see it.
    #[test]
    fn exotic_spaces_become_ordinary_ones() {
        assert_eq!(normalize_unicode("a\u{00A0}b\u{202F}c"), "a b c");
    }

    /// Ordinary text is left exactly as it is — including non-Latin scripts,
    /// which none of these rules has any business rewriting.
    #[test]
    fn ordinary_text_is_untouched() {
        assert_eq!(normalize_unicode("Hello, world."), "Hello, world.");
        assert_eq!(normalize_unicode("¿Dónde está?"), "¿Dónde está?");
        assert_eq!(normalize_unicode("日本語のテキスト"), "日本語のテキスト");
    }

    // ── fillers ────────────────────────────────────────────────────────────

    #[test]
    fn vocalized_fillers_are_removed() {
        assert_eq!(
            remove_fillers("um so uh I think erm we should ship it", &[]),
            "so I think we should ship it"
        );
    }

    #[test]
    fn a_filler_with_a_comma_takes_the_comma_with_it() {
        assert_eq!(
            remove_fillers("I think, um, we should", &[]),
            "I think, we should"
        );
    }

    /// Dropping the token must not drop the sentence: the full stop moves back
    /// onto the previous word.
    #[test]
    fn a_filler_ending_a_sentence_leaves_the_full_stop_behind() {
        assert_eq!(
            remove_fillers("that is all um. Next thing", &[]),
            "that is all. Next thing"
        );
    }

    /// The rule matches sounds, not words. Anything that could be a real word
    /// is left alone — a cleanup that silently edits meaning is worse than no
    /// cleanup.
    #[test]
    fn words_that_merely_look_like_fillers_survive() {
        for text in [
            "I like it",
            "so we ship",
            "you know the answer",
            "a hum in the room",
            "the ahead of us",
        ] {
            assert_eq!(remove_fillers(text, &[]), text, "rewrote: {text}");
        }
    }

    /// Case and trailing punctuation do not hide a filler.
    #[test]
    fn fillers_are_matched_regardless_of_case_or_punctuation() {
        assert_eq!(remove_fillers("Um, hello", &[]), "hello");
        assert_eq!(remove_fillers("HMM HELLO", &[]), "HELLO");
    }

    #[test]
    fn every_listed_sound_is_removed() {
        for sound in FILLERS {
            assert_eq!(
                remove_fillers(&format!("I think {sound}, we should"), &[]),
                "I think we should",
                "kept: {sound}"
            );
        }
    }

    /// A hum of agreement is one sound however it is written, in one token or
    /// two. The sounds that mean "no" or "careful" are words and stay.
    #[test]
    fn a_hum_of_agreement_goes_in_every_spelling() {
        for text in ["Mm-hmm, it works", "uh-huh it works", "Uh huh, it works"] {
            assert_eq!(remove_fillers(text, &[]), "it works", "from: {text}");
        }
        assert_eq!(remove_fillers("Uh huh. It works", &[]), "It works");
        for text in ["uh-uh, not that one", "uh-oh, it broke", "so we go, huh?"] {
            assert_eq!(remove_fillers(text, &[]), text, "rewrote: {text}");
        }
    }

    /// These sounds say something, and "oh" belongs to the word after it:
    /// "oh no" without it is "no".
    #[test]
    fn sounds_that_say_something_stay() {
        for sound in KEPT_SOUNDS {
            let text = format!("{sound} no, it works");
            assert_eq!(remove_fillers(&text, &[]), text);
            assert!(!FILLERS.contains(sound), "{sound} is on both lists");
        }
        for text in [
            "Oh no, I forgot",
            "oh well, next time",
            "four oh one",
            "wow, it works",
            "Ugh, Mondays.",
            "Argh, it broke again",
        ] {
            assert_eq!(remove_fillers(text, &[]), text, "rewrote: {text}");
        }
    }

    /// A groan is meant, so it stays with every rule at its default, while the
    /// sounds around it go.
    #[test]
    fn a_groan_stays_and_a_hum_goes() {
        let tidy = |text: &str| clean(text, &Rules::default(), &[]);
        assert_eq!(tidy("Ugh, Mondays."), "Ugh, Mondays.");
        assert_eq!(tidy("um, ugh, uh, Mondays"), "Ugh, Mondays");
        for sound in ["um", "uh-huh", "mm-hmm"] {
            assert_eq!(tidy(&format!("{sound}, Mondays.")), "Mondays.");
        }
    }

    /// "mm" and "Ah" are units after a number, and fillers everywhere else.
    #[test]
    fn a_unit_after_a_number_stays() {
        for text in [
            "the hole is 25 mm deep",
            "a 100 Ah battery",
            "twenty five mm wide",
        ] {
            assert_eq!(remove_fillers(text, &[]), text, "rewrote: {text}");
        }
        assert_eq!(remove_fillers("mm I think so", &[]), "I think so");
        assert_eq!(
            remove_fillers("about 25, mm, maybe 30", &[]),
            "about 25, maybe 30"
        );
        assert_eq!(remove_fillers("in 2021 uh we grew", &[]), "in 2021 we grew");
    }

    /// A word in capitals is an acronym, unless the whole transcript is in
    /// capitals and they say nothing.
    #[test]
    fn a_filler_in_capitals_is_an_acronym() {
        for text in ["she went to the ER today", "we trained an HMM first"] {
            assert_eq!(remove_fillers(text, &[]), text, "rewrote: {text}");
        }
        assert_eq!(remove_fillers("UM, I THINK SO", &[]), "I THINK SO");
    }

    /// An ellipsis after a filler is the pause the speaker made, not the end
    /// of a sentence.
    #[test]
    fn an_ellipsis_after_a_filler_stays_a_pause() {
        assert_eq!(
            remove_fillers("I was um... thinking", &[]),
            "I was... thinking"
        );
        assert_eq!(remove_fillers("Um... hello", &[]), "hello");
        assert_eq!(
            remove_fillers("I was, um... thinking", &[]),
            "I was, thinking"
        );
    }

    /// The comma that led up to the filler goes when the filler's full stop
    /// takes its place.
    #[test]
    fn a_full_stop_handed_back_replaces_the_comma() {
        assert_eq!(
            remove_fillers("that is all, um. Next thing", &[]),
            "that is all. Next thing"
        );
        assert_eq!(
            remove_fillers("is that all, uh? Yes", &[]),
            "is that all? Yes"
        );
    }

    // ── filler words ───────────────────────────────────────────────────────

    /// Removed where a filler, with the result; kept where a word.
    fn words(removed: &[(&str, &str)], kept: &[&str]) {
        for (text, want) in removed {
            assert_eq!(remove_filler_words(text, &[]), *want, "from: {text}");
        }
        for text in kept {
            assert_eq!(remove_filler_words(text, &[]), *text, "rewrote: {text}");
        }
    }

    #[test]
    fn you_know_goes_where_pauses_set_it_off() {
        words(
            &[
                ("it's, you know, hard", "it's, hard"),
                ("You know, the plan works", "The plan works"),
                (
                    "It broke. You know, we start over.",
                    "It broke. We start over.",
                ),
                ("it's hard, you know.", "it's hard."),
                ("it's hard, you know", "it's hard"),
            ],
            &[
                "you know the answer",
                "do you know, I forgot",
                "as you know, it is late",
                "you know what, let's go",
                "it's hard, you know?",
            ],
        );
    }

    #[test]
    fn i_mean_goes_before_a_pause() {
        words(
            &[
                ("I mean, it works", "It works"),
                (
                    "It broke. I mean, we start over.",
                    "It broke. We start over.",
                ),
                ("it works, I mean, mostly", "it works, mostly"),
            ],
            &[
                "that's what I mean",
                "I mean it",
                "I mean what I say, always",
                "what do I mean, exactly",
                "you know what I mean.",
            ],
        );
    }

    #[test]
    fn like_goes_between_pauses() {
        words(
            &[
                ("it was, like, huge", "it was, huge"),
                ("Like, I don't know", "I don't know"),
                ("It broke. Like, we start over.", "It broke. We start over."),
            ],
            &[
                "I like it",
                "it looks like a banana",
                "something like, ten of them",
                "things I like, mostly",
                "I was like, no way",
            ],
        );
    }

    /// "Like" between commas is also what a list of verbs looks like.
    #[test]
    fn like_stays_in_a_list() {
        words(
            &[],
            &[
                "Like, comment, and subscribe",
                "I love, like, and respect her",
                "to see, like, or share a post",
            ],
        );
    }

    #[test]
    fn basically_goes_when_it_opens_a_sentence() {
        words(
            &[
                ("Basically, it works", "It works"),
                (
                    "It broke. Basically, we start over.",
                    "It broke. We start over.",
                ),
            ],
            &[
                "it basically works",
                "Basically it works",
                "it works, basically, as planned",
            ],
        );
    }

    #[test]
    fn so_goes_when_it_opens_the_text_with_a_pause() {
        words(
            &[
                ("So, the plan is set", "The plan is set"),
                ("so, the plan is set", "the plan is set"),
                ("So... the plan is set", "The plan is set"),
            ],
            &[
                "So we stayed home",
                "so that we can ship, we test",
                "So far, so good",
                "It rained. So, we stayed home.",
                "it rained, so, we stayed home",
                "So.",
                "So?",
            ],
        );
    }

    #[test]
    fn okay_so_goes_when_it_opens_the_text() {
        words(
            &[
                ("Okay, so the plan is set", "The plan is set"),
                ("okay so the plan is set", "the plan is set"),
                ("Ok so, here it is", "Here it is"),
            ],
            &[
                "Okay, I will",
                "Okay.",
                "Okay. So we start.",
                "is that okay so far",
                "okay so",
            ],
        );
    }

    /// The words this rule could have listed and does not: each is a real
    /// word too often, or too rare to have been measured.
    #[test]
    fn other_fillers_of_speech_are_left_alone() {
        words(
            &[],
            &[
                "Well, I think so",
                "Okay, see you at five",
                "Right, let's go",
                "Actually, make it Tuesday",
                "Honestly, I don't mind",
                "it's kind of big",
                "we sort of agreed",
                "Yeah, that works",
                "Oh, and bring the charger",
            ],
        );
    }

    /// Fillers come in rows, and each one stands at the start once the ones
    /// before it are gone.
    #[test]
    fn fillers_in_a_row_all_go() {
        words(
            &[
                ("So, you know, I mean, it works.", "It works."),
                ("Okay, so, basically, it works.", "It works."),
                ("you know, you know, it's hard", "it's hard"),
                ("it's, like like, really hard", "it's, really hard"),
                ("it's hard, like, you know", "it's hard"),
            ],
            &[],
        );
    }

    /// A filler sound is not a word: the rule looks through it for the start
    /// of the text, and leaves it for its own rule.
    #[test]
    fn filler_sounds_are_looked_through() {
        assert_eq!(
            remove_filler_words("Um, so, the plan is set", &[]),
            "Um, the plan is set"
        );
        assert_eq!(
            remove_filler_words("it's hard, uh, you know, to say", &[]),
            "it's hard, uh, to say"
        );
    }

    /// A text of nothing but fillers is an answer: "You know." says something.
    #[test]
    fn a_text_of_nothing_but_filler_words_stays() {
        words(
            &[],
            &["You know.", "So, you know.", "I mean, like, you know"],
        );
    }

    /// What somebody is quoted as saying stays as they said it.
    #[test]
    fn a_quoted_filler_stays() {
        words(
            &[],
            &[
                "she said, \"you know, it works\"",
                "the song is 'Like, Wow'",
                "it's (you know, the old one) fine",
            ],
        );
    }

    #[test]
    fn a_term_is_never_removed_as_a_filler_word() {
        let terms = vocabulary(&["You Know", "Like"]);
        for text in ["we played, You Know, twice", "press, Like, twice"] {
            assert_eq!(remove_filler_words(text, &terms), text, "rewrote: {text}");
        }
        assert_eq!(
            remove_filler_words("I mean, press Like twice", &terms),
            "Press Like twice"
        );
    }

    /// Without punctuation nothing says where the speaker paused, so the rule
    /// removes almost nothing.
    #[test]
    fn a_transcript_without_punctuation_keeps_its_filler_words() {
        words(
            &[("okay so the plan is set", "the plan is set")],
            &[
                "so the plan is you know to ship",
                "i mean it works like you know mostly",
                "basically it works",
            ],
        );
    }

    // ── dedupe ─────────────────────────────────────────────────────────────

    #[test]
    fn a_stuttered_word_collapses() {
        assert_eq!(dedupe_words("the the cat sat", &[]), "the cat sat");
        assert_eq!(dedupe_words("I I think", &[]), "I think");
    }

    /// English doubles some words legitimately; the rule must not "fix" them.
    #[test]
    fn legitimate_doubles_survive() {
        assert_eq!(dedupe_words("I had had enough", &[]), "I had had enough");
        assert_eq!(
            dedupe_words("the thing that that broke", &[]),
            "the thing that that broke"
        );
    }

    /// The copy carrying punctuation is the one that survives, so the comma is
    /// not collapsed away with the stutter.
    #[test]
    fn the_punctuated_copy_of_a_stutter_wins() {
        assert_eq!(dedupe_words("well well, no", &[]), "well, no");
    }

    #[test]
    fn non_adjacent_repeats_are_left_alone() {
        assert_eq!(
            dedupe_words("the cat and the dog", &[]),
            "the cat and the dog"
        );
    }

    /// What follows the stutter follows its second copy, so that copy's
    /// punctuation stays; the first copy keeps its capital.
    #[test]
    fn a_stutter_keeps_the_punctuation_of_its_second_copy() {
        assert_eq!(dedupe_words("I, I think so", &[]), "I think so");
        assert_eq!(dedupe_words("The the, cat sat", &[]), "The, cat sat");
        assert_eq!(dedupe_words("it it. Next", &[]), "it. Next");
    }

    /// A copy that was broken off goes, and the one the speaker finished
    /// stays, with the capital and the quotation mark the first one had.
    #[test]
    fn the_copy_that_was_broken_off_goes() {
        for (text, want) in [
            (
                "So yeah, on- on the first question",
                "So yeah, on the first question",
            ),
            ("I- I of course", "I of course"),
            ("the- the- the same", "the same"),
            ("in the- in the morning", "in the morning"),
            ("in- the in the morning", "in the morning"),
            ("The- the same. We- we go", "The same. We go"),
            ("on the The- the same", "on the same"),
            ("he said \"on- on the first\"", "he said \"on the first\""),
            ("the\u{2014} the same", "the same"),
            ("on on- the first", "on the first"),
            // A hyphen inside a word is the word's own.
            ("a well-known well-known fact", "a well-known fact"),
            ("a well-known- well-known fact", "a well-known fact"),
        ] {
            assert_eq!(dedupe_words(text, &[]), want, "from: {text}");
        }
    }

    /// The same copy goes in what a caller that maps the cuts onto its own
    /// text is told.
    #[test]
    fn the_broken_off_copy_is_the_one_marked() {
        let rules = Rules::default();
        let (cut, kept) = (Some(Cut::Repeat), None);
        assert_eq!(cuts("on- on the", &rules, &[]), [cut, kept, kept]);
        assert_eq!(
            cuts("the- the- the same", &rules, &[]),
            [cut, cut, kept, kept]
        );
        assert_eq!(cuts("on on the", &rules, &[]), [kept, cut, kept]);
    }

    /// A dash that stands between two equal words is punctuation, and both
    /// words stay.
    #[test]
    fn a_dash_between_two_equal_words_keeps_both() {
        for text in ["yes - yes", "it works - works well"] {
            assert_eq!(dedupe_words(text, &[]), text, "rewrote: {text}");
        }
    }

    #[test]
    fn a_stuttered_phrase_collapses() {
        for (text, want) in [
            ("I think I think we should", "I think we should"),
            ("Because if you, if you add one", "Because if you add one"),
            ("Would be would be nice", "Would be nice"),
            ("it will, it will, it will be fine", "it will be fine"),
            ("we went to the to the store", "we went to the store"),
            (
                "I can't remember the I can't remember the names",
                "I can't remember the names",
            ),
            ("we can can we can do it", "we can do it"),
        ] {
            assert_eq!(dedupe_words(text, &[]), want, "from: {text}");
        }
    }

    /// A sign said twice is two signs, and a command said twice is meant
    /// twice.
    #[test]
    fn doubled_signs_and_commands_survive() {
        for text in [
            "run it with dash dash verbose",
            "new line new line",
            "a new line, new line and then the rest",
            "New paragraph. New paragraph.",
            "if x equals equals y",
            "cd dot dot slash",
            "cd dot dot slash dot dot slash src",
            "written in C plus plus",
            "std colon colon fmt",
            "forward slash forward slash a comment",
            "back slash back slash server",
            "less than less than",
            "tab tab enter enter",
            // A real stutter that stays, as the safer mistake.
            "the dash, dash goes first",
        ] {
            assert_eq!(dedupe_words(text, &[]), text, "rewrote: {text}");
        }
    }

    /// Only a double made of signs alone is kept: with another word in it, it
    /// is a repeat like any other.
    #[test]
    fn a_repeat_with_a_sign_in_it_collapses() {
        for (text, want) in [
            ("the dash the dash goes first", "the dash goes first"),
            ("a new line a new line here", "a new line here"),
            ("the new the new line", "the new line"),
            ("dash dash the the file", "dash dash the file"),
            ("in the in the morning", "in the morning"),
        ] {
            assert_eq!(dedupe_words(text, &[]), want, "from: {text}");
        }
    }

    /// Every sign is spelled as the rule sees it, or it would never match.
    #[test]
    fn every_listed_sign_survives_a_double() {
        for sign in SPOKEN_SIGNS {
            let text = format!("{sign} {sign}");
            assert_eq!(dedupe_words(&text, &[]), text);
        }
    }

    /// A number said twice is two numbers.
    #[test]
    fn doubled_numbers_survive() {
        for text in [
            "in twenty twenty one",
            "one point eight eight",
            "call nine one one",
            "a 50 50 chance",
            "double oh oh seven",
            "one two one two",
        ] {
            assert_eq!(dedupe_words(text, &[]), text, "rewrote: {text}");
        }
        assert_eq!(dedupe_words("the two the two of us", &[]), "the two of us");
    }

    /// The last word of one sentence and the first of the next are two
    /// words.
    #[test]
    fn a_word_doubled_across_a_sentence_end_survives() {
        for text in [
            "What am I? I don't know.",
            "It ends in telecom. Telecom grew.",
            "Thank you. Thank you.",
            "ask J. J. Park",
        ] {
            assert_eq!(dedupe_words(text, &[]), text, "rewrote: {text}");
        }
        assert_eq!(dedupe_words("the... the cat", &[]), "the cat");
    }

    /// Said twice on purpose, for emphasis or because that is the word.
    #[test]
    fn emphasis_and_spelling_survive() {
        for text in [
            "a very, very good day",
            "really really simple",
            "Yeah, yeah, I know",
            "no, no, no, no",
            "bye bye",
            "ha ha, good one",
            "spelled L L O Y D",
        ] {
            assert_eq!(dedupe_words(text, &[]), text, "rewrote: {text}");
        }
    }

    /// "is is" was a stutter at every place it was measured, so it is not
    /// among the exceptions.
    #[test]
    fn a_doubled_is_collapses() {
        assert_eq!(
            dedupe_words("the wheel is is useful", &[]),
            "the wheel is useful"
        );
        assert_eq!(dedupe_words("it was was late", &[]), "it was late");
        assert_eq!(dedupe_words("a a plan", &[]), "a plan");
    }

    // ── punctuation ────────────────────────────────────────────────────────

    #[test]
    fn spacing_around_punctuation_is_repaired() {
        assert_eq!(fix_punctuation("hello , world ."), "hello, world.");
        assert_eq!(fix_punctuation("wait.what"), "wait. what");
    }

    /// A mark between two figures belongs to the number, and the mark that
    /// ends the sentence after it still gets its space.
    #[test]
    fn a_mark_inside_a_number_stays_where_it_is() {
        for text in ["3.5", "1,000,000", "10:30", "version 1.2.3", "$1,299.99."] {
            assert_eq!(fix_punctuation(text), text, "rewrote: {text}");
        }
        assert_eq!(
            fix_punctuation("it costs 3.5 ,or 4.Then 5"),
            "it costs 3.5, or 4. Then 5"
        );
        assert_eq!(fix_punctuation("from 1 , 2 and 3"), "from 1, 2 and 3");
        assert_eq!(
            clean("um it grew 3.5 percent by 10:30", &Rules::default(), &[]),
            "It grew 3.5 percent by 10:30"
        );
    }

    #[test]
    fn punctuation_pile_ups_collapse() {
        assert_eq!(fix_punctuation("hello,, world"), "hello, world");
        assert_eq!(fix_punctuation("wait.. what"), "wait... what");
    }

    /// An ellipsis is a pause the speaker made; it stays one.
    #[test]
    fn an_ellipsis_survives_as_an_ellipsis() {
        assert_eq!(fix_punctuation("well... maybe"), "well... maybe");
    }

    #[test]
    fn brackets_lose_their_inner_padding() {
        assert_eq!(fix_punctuation("a ( b ) c"), "a (b) c");
    }

    /// A dot with no space after it is not a sentence boundary, so neither an
    /// abbreviation nor a decimal gets recased.
    #[test]
    fn a_dot_inside_a_word_is_not_a_sentence_boundary() {
        assert_eq!(
            sentence_case("we shipped 3.5 today"),
            "We shipped 3.5 today"
        );
        assert_eq!(sentence_case("e.g. this one"), "E.g. This one");
    }

    #[test]
    fn a_closing_quote_after_a_stop_is_not_pushed_apart() {
        assert_eq!(
            fix_punctuation("he said \"go.\" then left"),
            "he said \"go.\" then left"
        );
    }

    // ── whitespace + casing ────────────────────────────────────────────────

    #[test]
    fn whitespace_runs_collapse_and_ends_are_trimmed() {
        assert_eq!(collapse_whitespace("  a   b \n\t c  "), "a b c");
    }

    #[test]
    fn sentences_are_capitalized() {
        assert_eq!(
            sentence_case("hello there. how are you? fine!"),
            "Hello there. How are you? Fine!"
        );
    }

    #[test]
    fn the_lone_pronoun_is_capitalized() {
        assert_eq!(
            sentence_case("so i think i'm right"),
            "So I think I'm right"
        );
    }

    /// Only a standalone "i" is the pronoun. Casing "iPhone" or "i.e." would be
    /// a rewrite, not a fix.
    #[test]
    fn other_words_starting_with_i_are_left_alone() {
        assert_eq!(sentence_case("the iPhone is here"), "The iPhone is here");
        assert_eq!(sentence_case("that is, i.e. this"), "That is, i.e. This");
    }

    /// Existing casing elsewhere in the sentence is the engine's, not this
    /// module's, business.
    #[test]
    fn interior_casing_is_preserved() {
        assert_eq!(sentence_case("we use NASA data"), "We use NASA data");
    }

    // ── the pipeline ───────────────────────────────────────────────────────

    /// The case the backend exists for: a raw dictation transcript in, a clean
    /// sentence out.
    #[test]
    fn a_raw_dictation_transcript_comes_out_clean() {
        let raw = "um so i i think that uh we should  ship it \u{2014} you know , today .";
        assert_eq!(
            clean(raw, &Rules::default(), &[]),
            "So I think that we should ship it - you know, today."
        );
    }

    #[test]
    fn every_rule_can_be_switched_off() {
        let raw = "um  the the thing ,  yes";
        let off = Rules {
            normalize_unicode: false,
            remove_fillers: false,
            remove_filler_words: false,
            dedupe_words: false,
            fix_punctuation: false,
            collapse_whitespace: false,
            sentence_case: false,
            vocabulary_spelling: false,
        };
        assert_eq!(clean(raw, &off, &[]), raw, "all rules off must be a no-op");
    }

    /// Every rule on: what a user gets who switches the filler words on too.
    fn all_rules() -> Rules {
        Rules {
            remove_filler_words: true,
            ..Rules::default()
        }
    }

    /// The filler words are the one rule a user has to ask for.
    #[test]
    fn filler_words_stay_until_the_rule_is_switched_on() {
        let raw = "so, i think that, you know, we should ship it , today .";
        assert_eq!(
            clean(raw, &Rules::default(), &[]),
            "So, I think that, you know, we should ship it, today."
        );
        assert_eq!(
            clean(raw, &all_rules(), &[]),
            "I think that, we should ship it, today."
        );
    }

    /// The three token rules feed each other: the filler word goes first,
    /// which brings the stutter together.
    #[test]
    fn the_token_rules_work_together() {
        assert_eq!(
            clean(
                "Um, so, I, you know, I think, uh, it it works.",
                &all_rules(),
                &[]
            ),
            "I think, it works."
        );
        assert_eq!(
            clean("okay so um the plan , like , works", &all_rules(), &[]),
            "The plan, works"
        );
    }

    /// A mark that stands alone belongs to the word before it, so the rules
    /// see the pause it writes.
    #[test]
    fn a_mark_standing_alone_counts_as_a_pause() {
        assert_eq!(
            clean("it is , you know , hard .", &all_rules(), &[]),
            "It is, hard."
        );
        assert_eq!(
            clean("that is all , um . next thing", &Rules::default(), &[]),
            "That is all. Next thing"
        );
    }

    /// The promise the README makes: a word comes out only if it went in, and
    /// in the same order.
    #[test]
    fn no_rule_ever_adds_a_word() {
        let said = |text: &str| -> Vec<String> {
            text.split_whitespace()
                .map(core_word)
                .filter(|word| !word.is_empty())
                .collect()
        };
        for raw in SPEECH {
            for rules in [Rules::default(), all_rules()] {
                let cleaned = clean(raw, &rules, &[]);
                let mut given = said(raw).into_iter();
                for word in said(&cleaned) {
                    assert!(
                        given.any(|candidate| candidate == word),
                        "{word:?} was not said, or not there: {raw:?} -> {cleaned:?}"
                    );
                }
            }
        }
    }

    /// Made-up dictation with everything the token rules look for in it.
    const SPEECH: &[&str] = &[
        "So yeah, on- on the first question, the- the- the same, in the- in the morning",
        "um so, i i think that, you know, we should  ship it , today .",
        "Okay, so, basically, I mean, it works. You know, mostly.",
        "So, um, you know, I, I think I think it's, like, fine, you know.",
        "I, you know, I think so",
        "it's, like like, really hard, you know",
        "You know, so, the plan is is set. Uh huh.",
        "we can can we can do it, mm-hmm, in twenty twenty one",
        "So, so the plan, I mean, the plan is, um... simple",
        "Like, comment, and subscribe. Like, really.",
        "What am I? I don't know. You know?",
        "Oh no, the the ER is 25 mm, like, away",
        "you know you know, it's it's, it's fine",
        "So. Um. Okay, so.",
        "I mean, I mean it. I mean, I do.",
        "\"So, you know,\" she said, \"it works.\"",
    ];

    /// Rules are independent: switching one off leaves the others working.
    #[test]
    fn rules_are_individually_switchable() {
        let raw = "um the the thing";
        let keep_fillers = Rules {
            remove_fillers: false,
            ..Rules::default()
        };
        assert_eq!(clean(raw, &keep_fillers, &[]), "Um the thing");

        let keep_stutter = Rules {
            dedupe_words: false,
            ..Rules::default()
        };
        assert_eq!(clean(raw, &keep_stutter, &[]), "The the thing");
    }

    /// Cleaning something already clean must not change it. This is the
    /// property that keeps the backend from slowly degrading a transcript that
    /// passes through it twice.
    #[test]
    fn cleaning_is_idempotent() {
        for raw in [
            "um so i think, uh, we should ship it today.",
            "the the cat sat on  the mat",
            "\u{201C}hello\u{201D} \u{2014} she said\u{2026}",
            "wait.. what?? really",
        ] {
            let once = clean(raw, &Rules::default(), &[]);
            let twice = clean(&once, &Rules::default(), &[]);
            assert_eq!(once, twice, "second pass changed: {raw:?} -> {once:?}");
        }
    }

    /// The same with the filler words on, where one rule's cut is the next
    /// rule's chance: "I, you know, I think" must not need two passes.
    #[test]
    fn cleaning_with_filler_words_is_idempotent() {
        for raw in SPEECH {
            for rules in [Rules::default(), all_rules()] {
                let once = clean(raw, &rules, &[]);
                let twice = clean(&once, &rules, &[]);
                assert_eq!(once, twice, "second pass changed: {raw:?} -> {once:?}");
            }
        }
    }

    /// The cuts name the rule that made them, token by token of the text as
    /// given.
    #[test]
    fn cuts_say_which_rule_took_each_token() {
        assert_eq!(
            cuts("So, um, the the plan, you know, works.", &all_rules(), &[]),
            [
                Some(Cut::Word),
                Some(Cut::Sound),
                None,
                Some(Cut::Repeat),
                None,
                Some(Cut::Word),
                Some(Cut::Word),
                None,
            ]
        );
        assert_eq!(
            cuts("So, um, the the plan", &Rules::default(), &[]),
            [None, Some(Cut::Sound), None, Some(Cut::Repeat), None]
        );
        assert_eq!(cuts("", &all_rules(), &[]), Vec::new());
    }

    /// A transcript of nothing but fillers cleans to nothing. The daemon reads
    /// an empty answer as "keep the raw text", so this is a safe outcome rather
    /// than a lost transcript.
    #[test]
    fn an_all_filler_transcript_cleans_to_nothing() {
        assert_eq!(clean("um uh hmm", &Rules::default(), &[]), "");
    }

    #[test]
    fn empty_and_whitespace_input_stay_empty() {
        assert_eq!(clean("", &Rules::default(), &[]), "");
        assert_eq!(clean("   \n ", &Rules::default(), &[]), "");
    }

    /// The rules must never panic on adversarial input; a post-processor that
    /// crashes takes the transcript with it.
    #[test]
    fn odd_input_does_not_panic() {
        for raw in [
            ",,,,",
            "...",
            "((((",
            "'",
            "\u{200B}\u{200B}",
            "a".repeat(10_000).as_str(),
            "é\u{0301}",
        ] {
            let _ = clean(raw, &Rules::default(), &[]);
        }
    }

    // ── the user's vocabulary ──────────────────────────────────────────────

    #[test]
    fn a_term_is_written_the_way_the_user_spelled_it() {
        let terms = vocabulary(&["iPhone", "GitHub", "CubeCL"]);
        assert_eq!(
            respell_vocabulary("my iphone, a github repo and IPHONE again", &terms),
            "my iPhone, a GitHub repo and iPhone again"
        );
        assert_eq!(
            respell_vocabulary("cubecl's kernels", &terms),
            "CubeCL's kernels"
        );
    }

    /// Only whole words: a term is not respelled inside a longer word.
    #[test]
    fn a_term_inside_a_longer_word_is_left_alone() {
        let terms = vocabulary(&["GitHub", "iOS"]);
        assert_eq!(
            respell_vocabulary("githubusercontent and bios", &terms),
            "githubusercontent and bios"
        );
    }

    #[test]
    fn a_term_of_several_words_is_matched_across_any_whitespace() {
        let terms = vocabulary(&["Super Voice"]);
        assert_eq!(
            respell_vocabulary("open super voice, then super\n  voice", &terms),
            "open Super Voice, then Super\n  Voice"
        );
        assert_eq!(respell_vocabulary("supervoice", &terms), "supervoice");
    }

    /// A single word that is all capitals, all lowercase or merely capitalized
    /// is an ordinary word too. Applying it would rewrite the user's sentences
    /// instead of their term.
    #[test]
    fn a_term_that_is_also_an_ordinary_word_recases_nothing() {
        let terms = vocabulary(&["Go", "IT", "rebase", "Rust", "main branch"]);
        for text in [
            "we go home and it works",
            "Rebase onto the main branch",
            "Main branch is green, rust never sleeps",
        ] {
            assert_eq!(respell_vocabulary(text, &terms), text, "rewrote: {text}");
        }
    }

    #[test]
    fn a_term_keeps_its_spelling_starting_a_sentence() {
        assert_eq!(
            clean(
                "iphone sales grew. so did macos.",
                &Rules::default(),
                &vocabulary(&["iPhone", "macOS"])
            ),
            "iPhone sales grew. So did macOS."
        );
    }

    /// The vocabulary names words the user said on purpose, so the token rules
    /// never cut one out.
    #[test]
    fn a_term_is_never_removed_as_a_filler() {
        assert_eq!(
            remove_fillers("um Ah Puch was a god", &vocabulary(&["Ah Puch"])),
            "Ah Puch was a god"
        );
        assert_eq!(
            remove_fillers("say hmm, uh, now", &vocabulary(&["hmm"])),
            "say hmm, now"
        );
    }

    #[test]
    fn a_term_that_doubles_a_word_is_not_a_stutter() {
        let terms = vocabulary(&["Bora Bora"]);
        assert_eq!(
            dedupe_words("we flew to Bora Bora", &terms),
            "we flew to Bora Bora"
        );
        assert_eq!(dedupe_words("the the trip", &terms), "the trip");
    }

    /// A term protects the double it spells, not a stutter on itself.
    #[test]
    fn a_stutter_on_a_term_still_collapses() {
        assert_eq!(
            dedupe_words("Rust Rust is fast", &vocabulary(&["Rust"])),
            "Rust is fast"
        );
    }

    #[test]
    fn a_dictated_transcript_comes_out_in_the_users_spelling() {
        let terms = vocabulary(&["iPhone", "GitHub", "Bora Bora"]);
        assert_eq!(
            clean(
                "um i pushed it to github from my iphone iphone in bora bora .",
                &Rules::default(),
                &terms
            ),
            "I pushed it to GitHub from my iPhone in Bora Bora."
        );
    }

    #[test]
    fn spelling_can_be_switched_off() {
        let rules = Rules {
            vocabulary_spelling: false,
            ..Rules::default()
        };
        assert_eq!(
            clean("my iphone", &rules, &vocabulary(&["iPhone"])),
            "My iphone"
        );
    }

    #[test]
    fn cleaning_with_a_vocabulary_is_idempotent() {
        let terms = vocabulary(&["iPhone", "Super Voice", "Bora Bora"]);
        for raw in [
            "iphone iphone in bora bora. super voice um works",
            "IPHONE. iPhone.",
        ] {
            let once = clean(raw, &Rules::default(), &terms);
            let twice = clean(&once, &Rules::default(), &terms);
            assert_eq!(once, twice, "second pass changed: {raw:?} -> {once:?}");
        }
    }

    /// Terms come from the user, so none of them may make a rule panic.
    #[test]
    fn odd_terms_do_not_panic() {
        let terms = vocabulary(&[
            "",
            " ",
            "--",
            ",",
            "\u{e9}\u{301}",
            "A B C D E F",
            "\u{130}stanbul",
        ]);
        for raw in [
            "",
            "a b c d e f",
            "-- , --",
            "istanbul \u{130}STANBUL",
            "\u{e9}\u{301}",
        ] {
            let _ = clean(raw, &Rules::default(), &terms);
        }
    }
}
