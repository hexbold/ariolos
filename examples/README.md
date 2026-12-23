# Examples

Choose **Open…** in Studio and select `Project.ariolos` in any of these folders. To experiment without changing the original, copy the folder first.

* [Night Ferry](night-ferry/score.ly) is the piano piece in the [Studio screenshot](../README.md). Listen for the crescendo into bar four and the return of the melody in bar nine.
* [Slow Waltz](piano-miniature/score.ly) is a piano miniature with fingering and pedal markings.
* [Andante](string-quartet/score.ly) is scored for two violins, viola and cello.
* [Morning Song](song/score.ly) sets a vocal line with lyrics and chord symbols over a piano part.

## Check and export a score

After a [build from source](../README.md#build-from-source), run these commands from `studio/` to check *Night Ferry* and write `exports/night-ferry.pdf` in the project folder.

```sh
node ariolos check ../examples/night-ferry
node ariolos export ../examples/night-ferry --pdf
```

Studio saves edits to `score.ly` in [Strict LilyPond](../docs/notation.md) and keeps earlier versions in `.ariolos/history/`. Git ignores `exports/`, `performances/` and `.ariolos/` in these folders. See the [CLI guide](../docs/cli.md) for other export formats.
