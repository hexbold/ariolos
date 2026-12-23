`generate.ly` writes the generated word lists of ariolos-lex from the vocabulary of the installed LilyPond; each list names that version in its first line.
Run it in `crates/ariolos-lex/words` with `lilypond -dno-print-pages --loglevel=NONE generate/generate.ly` (exit status 0: every list was written), then run `cargo test -p ariolos-lex`.
The `own_*.txt` list is kept by hand, and the few names taken from the Notation Reference stand at the top of `generate.ly`: check both against the new version.
