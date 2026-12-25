# Super Voice — Tidy backend

[![coverage](https://img.shields.io/endpoint?url=https://super-libre.github.io/super-voice-tidy/coverage.json)](https://super-libre.github.io/super-voice-tidy/)

Tidies up your dictation before it is typed, as a post-processor for
[Super Voice](https://github.com/jorge-menjivar/super-voice):

```
um so i i think that uh we should  ship it from my iphone , today .
                          ↓
So I think that we should ship it from my iPhone, today.
```

- **Clean text:** it removes filler sounds, collapses stutters, repairs
  punctuation and spacing, and fixes sentence casing. Each rule is its own
  setting.
- **Filler words, if you ask:** one more setting removes "you know", "I mean"
  and "like" where they are fillers, and keeps them where they are words. It
  is off until you switch it on. See [Filler words](#filler-words).
- **Your vocabulary, your spelling:** terms from your dictation context, like
  `iPhone` or `GitHub`, come out the way you wrote them, and are never cut as a
  filler or a stutter.
- **Instant and private:** plain rules that run in microseconds, with no model
  to download and no network access, so your words never leave your machine.
  It never adds a word you didn't say.

## Filler sounds and stutters

Tidy removes the sounds people make while they look for the next word: um, uh,
er, erm, ah, eh, hm, hmm, mm, mhm, mm-hmm and uh-huh. Sounds that say
something stay: oh, ooh, aha, huh, ha ha, aw, ugh and argh. So do "25 mm" and
acronyms such as "ER".

A word, or a phrase of up to four words, said twice in a row is written once:
"the the" becomes "the", and "I think I think we should" becomes "I think we
should". What is said twice on purpose stays: numbers ("twenty twenty one"),
signs and commands you say by name ("dash dash", "new line new line"), "had
had", "that that", "no, no", "very, very", and a word that ends one sentence
and starts the next.

## Filler words

"Like", "so" and "you know" are fillers in speech and words in sentences. Tidy
tells them apart by the pause around them, which your transcription model
writes as a comma. With **Remove filler words** switched on:

```
So, if it rains, you know, we stay in. I mean, why not.
                          ↓
If it rains, we stay in. Why not.
```

| Removed | Where | Kept |
|---|---|---|
| you know | set off on both sides, by a comma or by the start or end of a sentence | "you know the answer", "as you know, it is late", "it's hard, you know?" |
| I mean | at the start of a sentence or after a comma, with a comma after it | "that's what I mean", "I mean it" |
| like | between commas, or at the start of a sentence with a comma after it | "I like it", "it looks like a banana", "Like, comment, and subscribe" |
| basically | at the start of a sentence, with a comma after it | "it basically works" |
| so | as the first word of the dictation, with a comma after it | "So we stayed home", "so that we can ship", "So far, so good" |
| okay so | as the first words of the dictation | "Okay, I will", "is that okay so far" |

Limits:

- The rule goes by the commas. With a transcription model that writes no
  punctuation, it removes only "okay so" at the start of a dictation.
- "Well", "okay", "right", "actually", "kind of" and "sort of" always stay.
  They are real words too often for a rule to tell.
- It is off by default because it is the one rule that removes words, and
  people also write "I mean" and "you know" on purpose.

How it was measured: three speech recognizers transcribed 7,935 recordings of
English meetings and earnings calls (the AMI and Earnings-22 corpora), which
gave 15,075 transcripts. The rule changed 7% of them. Of 146 removals read by
hand, 144 were fillers, 2 were unclear and none was a real word. That speech
is conversation, not dictation, so your own dictation may differ.

## Run it on a file

The same rules run on the command line, one text per line. You need a stable
Rust toolchain.

```sh
echo "um so, if it rains, you know, we we stay in ." | cargo run --quiet --release --example tidy -- --on remove_filler_words
```

```
If it rains, we stay in.
```

`--cuts` writes what was cut from each line instead of the text, one letter
per word, and `--help` lists the other arguments.

`fillers.json` holds the lists the rules go by: the filler sounds, the sounds
that stay, the doubles that stay, the number words and the spoken signs. A
tool that needs the same lists reads that file. `just lists` rewrites it from
the code.

## What it is

The Super Voice daemon does not compile model inference in-tree. It discovers
backends and drives each one over a `/v1` HTTP contract. This is one such
backend: a sandboxed WebAssembly component that answers `POST /v1/process` with
the cleaned transcript, with no network access at all.

## License

GPL-3.0-only. See `LICENSE`.
