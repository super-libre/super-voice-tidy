// SPDX-License-Identifier: GPL-3.0-only
//! The command line: Tidy's rules on text from standard input.
//!
//! One text per line in, one line out for each, so a file of transcripts
//! keeps its line numbers. The `tidy` example is the program around [`run`];
//! everything it does is here, where it is tested.

use std::io::{BufRead, Write};

use crate::clean::{Cut, cuts};
use crate::{RULE_NAMES, Rules, clean, lists_json, rules_from_options};

/// What `--help` prints.
pub const USAGE: &str = "\
Clean dictated text with Tidy's rules.

Reads standard input, one text per line, and writes each one cleaned on its
own line.

  --on RULES          switch rules on, by name, separated by commas
  --off RULES         switch rules off
  --only RULES        run these rules and no others
  --vocabulary TERMS  terms to keep and to spell as given, separated by commas
  --cuts              write no text, but one letter per word of each line:
                      k kept, f filler sound, w filler word, d said twice
  --lists             write the lists the rules go by as JSON, and stop
  --help              write this, and stop

Rules: normalize_unicode, remove_fillers, remove_filler_words, dedupe_words,
fix_punctuation, collapse_whitespace, sentence_case, vocabulary_spelling.
All are on unless switched off, except remove_filler_words, which is off
unless switched on.
";

/// What the arguments ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// Write each line cleaned.
    Clean,
    /// Write what the token rules cut from each line, a letter per word.
    Cuts,
    /// Write the lists as JSON.
    Lists,
    /// Write [`USAGE`].
    Help,
}

/// The arguments, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// What to write.
    pub job: Job,
    /// The rules to run.
    pub rules: Rules,
    /// The user's terms.
    pub vocabulary: Vec<String>,
}

/// Read the arguments after the program's name.
///
/// Rules are switched through [`rules_from_options`], the way the daemon's
/// option headers are, so a name means the same thing in both places.
///
/// # Errors
/// Names the argument or the rule it does not know, or the value that is
/// missing.
pub fn parse(args: &[String]) -> Result<Request, String> {
    let mut job = Job::Clean;
    let mut switches: Vec<(String, bool)> = Vec::new();
    let mut vocabulary = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("{arg} needs a value; see --help"))
        };
        match arg.as_str() {
            "--cuts" => job = Job::Cuts,
            "--lists" => job = Job::Lists,
            "--help" | "-h" => job = Job::Help,
            "--vocabulary" => vocabulary.extend(
                value()?
                    .split(',')
                    .map(str::trim)
                    .filter(|term| !term.is_empty())
                    .map(ToString::to_string),
            ),
            "--on" | "--off" | "--only" => {
                let names = value()?;
                if arg == "--only" {
                    switches.extend(RULE_NAMES.iter().map(|name| ((*name).to_string(), false)));
                }
                for name in names.split(',').map(str::trim) {
                    if !RULE_NAMES.contains(&name) {
                        return Err(format!(
                            "there is no rule named {name:?}; the rules are {}",
                            RULE_NAMES.join(", ")
                        ));
                    }
                    switches.push((name.to_string(), arg != "--off"));
                }
            }
            _ => return Err(format!("unknown argument {arg:?}; see --help")),
        }
    }
    // The last word on a rule wins, as on any command line.
    let rules = rules_from_options(|name| {
        switches
            .iter()
            .rev()
            .find(|(switched, _)| switched == name)
            .map(|(_, on)| on.to_string())
    });
    Ok(Request {
        job,
        rules,
        vocabulary,
    })
}

/// Do what `args` ask for with the lines of `input`, writing to `output`.
///
/// # Errors
/// What [`parse`] reports, or the failure to read `input` or write `output`.
pub fn run(args: &[String], input: impl BufRead, mut output: impl Write) -> Result<(), String> {
    let request = parse(args)?;
    let failed = |error: std::io::Error| error.to_string();
    match request.job {
        Job::Help => output.write_all(USAGE.as_bytes()).map_err(failed)?,
        Job::Lists => output.write_all(lists_json().as_bytes()).map_err(failed)?,
        Job::Clean | Job::Cuts => {
            for line in input.lines() {
                let line = line.map_err(failed)?;
                let answer = if request.job == Job::Cuts {
                    letters(&cuts(&line, &request.rules, &request.vocabulary))
                } else {
                    clean(&line, &request.rules, &request.vocabulary)
                };
                writeln!(output, "{answer}").map_err(failed)?;
            }
        }
    }
    output.flush().map_err(failed)
}

/// One letter per token: `k` kept, `f` filler sound, `w` filler word, `d`
/// said twice.
fn letters(cuts: &[Option<Cut>]) -> String {
    let letters: Vec<&str> = cuts
        .iter()
        .map(|cut| match cut {
            None => "k",
            Some(Cut::Sound) => "f",
            Some(Cut::Word) => "w",
            Some(Cut::Repeat) => "d",
        })
        .collect();
    letters.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{Job, USAGE, parse, run};
    use crate::{RULE_NAMES, Rules};

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(ToString::to_string).collect()
    }

    fn answer(arguments: &str, input: &str) -> String {
        let mut output = Vec::new();
        run(&args(arguments), input.as_bytes(), &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn each_line_comes_out_cleaned_on_its_own_line() {
        assert_eq!(
            answer("", "um so i i think\n\nthe the end .\n"),
            "So I think\n\nThe end.\n"
        );
    }

    /// With no arguments the rules are the ones a new install runs.
    #[test]
    fn no_arguments_mean_the_default_rules() {
        let request = parse(&[]).unwrap();
        assert_eq!(request.job, Job::Clean);
        assert_eq!(request.rules, Rules::default());
        assert_eq!(request.vocabulary, Vec::<String>::new());
    }

    #[test]
    fn rules_are_switched_by_their_option_names() {
        assert_eq!(
            answer("--on remove_filler_words", "So, um, you know, it works.\n"),
            "It works.\n"
        );
        assert_eq!(
            answer("--off remove_fillers,sentence_case", "um it works\n"),
            "um it works\n"
        );
        assert_eq!(
            answer("--only remove_fillers", "Um, the the END  .\n"),
            "the the END .\n"
        );
    }

    #[test]
    fn the_last_word_on_a_rule_wins() {
        let request = parse(&args(
            "--only dedupe_words --on sentence_case --off dedupe_words",
        ));
        let rules = request.unwrap().rules;
        assert!(rules.sentence_case);
        assert!(!rules.dedupe_words);
        assert!(!rules.remove_fillers);
    }

    #[test]
    fn the_vocabulary_is_kept_and_spelled() {
        let arguments = ["--vocabulary".to_string(), "iPhone, Ah Puch,".to_string()];
        let mut output = Vec::new();
        run(&arguments, &b"um ah puch has an iphone\n"[..], &mut output).unwrap();
        assert_eq!(output, b"Ah Puch has an iPhone\n");
    }

    /// The letters line up with the words of the line as it was given, so a
    /// caller can map them onto its own copy.
    #[test]
    fn cuts_are_one_letter_per_word() {
        assert_eq!(
            answer(
                "--cuts --on remove_filler_words",
                "So, um, the the plan, you know, works.\n\n"
            ),
            "w f k d k w w k\n\n"
        );
    }

    #[test]
    fn the_lists_are_the_file() {
        assert_eq!(answer("--lists", "ignored\n"), crate::lists_json());
    }

    #[test]
    fn help_names_every_rule() {
        let help = answer("--help", "");
        assert_eq!(help, USAGE);
        for name in RULE_NAMES {
            assert!(help.contains(name), "--help does not name {name}");
        }
    }

    #[test]
    fn what_it_does_not_know_is_an_error() {
        for bad in ["--loud", "--on", "--on remove_everything", "--vocabulary"] {
            let mut output = Vec::new();
            let result = run(&args(bad), &b"um\n"[..], &mut output);
            assert!(result.is_err(), "{bad:?} was accepted");
            assert!(output.is_empty(), "{bad:?} wrote something");
        }
    }
}
