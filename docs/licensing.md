# Licensing

Ariolos claims no rights in the music you write or the files you export. **Using Ariolos to make that music is subject to its noncommercial license.** Rights in music, lyrics, samples or other material you bring to a project still apply.

## Using Ariolos

Lukas Bold licenses Ariolos Studio, the command line, the engine and the documentation under the [PolyForm Noncommercial License 1.0.0](../LICENSE.md). You can read the source, run Ariolos and make changes for the purposes the license permits.

- Personal study and hobby projects are covered when you have no anticipated commercial use.
- The [organizations named in the license](../LICENSE.md#noncommercial-organizations) include schools, universities, charities and public research organizations. Their funding source does not affect that permission.
- For a commercial project, the license gives no general permission to use Ariolos. Check the [permitted purposes](../LICENSE.md#noncommercial-purposes) before you start.

This guide summarizes the terms. [LICENSE.md](../LICENSE.md) contains the full agreement, including the warranty disclaimer and the rules for correcting a violation.

## Sharing your work

**Scores and exports.** You can send a musician your own `score.ly`, a PDF, or a MIDI file without attaching the Ariolos software license. The same applies to your SVG, MusicXML, MuseScore, WAV and MP3 exports. Fonts and recorded sounds have their own terms below.

**Project folders and ZIP files.** Ariolos includes two guides, `AGENTS.md` and `ARIOLOS.md`. These files are Ariolos documentation. When sharing them, include the [license terms](../LICENSE.md) or [license URL](https://polyformproject.org/licenses/noncommercial/1.0.0) and the [required notice](../NOTICE). If the guides lack this information, send it alongside the project. Check the folder for drafts and recordings before you share it.

### Fonts in printed music

Ariolos draws music symbols as outlines in both PDF and SVG. The [SIL Open Font License](https://openfontlicense.org/open-font-license-official-text/) for Emmentaler and Bravura lets you use these fonts without placing the score itself under that license.

For titles, lyrics and other text, Ariolos uses TeX Gyre Schola. SVG files contain outlines. PDFs embed a subset of each face used, with its copyright notice. The [GUST Font License](../crates/ariolos-engrave/fonts/texgyre-schola/GUST-FONT-LICENSE.txt) uses the [LaTeX Project Public License](https://latex-project.org/lppl/lppl-1-3c/) and requests new names for modified fonts. Neither text explicitly addresses subsets embedded in PDFs. See the [font notices](../THIRD-PARTY-NOTICES.md#engraver-fonts) if you plan to distribute font files.

### Sound in recordings

A WAV or MP3 rendered with [MuseScore General HQ](https://musescore.org/en/handbook/3/soundfonts-and-sfz-files) contains sounds from that bank. The bank's MIT license requires its copyright and permission notices with copies or substantial portions of the bank. Its authors also require credits and copyright notices in derivative works. Their [license and credits](../studio/licenses/MuseScore_General_HQ.txt) do not say how this applies to a recording. If in doubt, include that file with the recording.

If you choose another SoundFont for export, check its terms for recordings and sample use.

## Distributing Ariolos

For copies of Ariolos or any part of it, including permitted changes, give each recipient the license terms or their URL and the exact line in [NOTICE](../NOTICE). The simplest way to do this with the source is to keep both `LICENSE.md` and `NOTICE`. Keep the [third-party notices](../THIRD-PARTY-NOTICES.md) and the license files for the components you distribute.

For the [release builds](../studio/release/README.md) for macOS, Windows and Linux, offer the matching third-party source archive alongside the apps. It includes patches and instructions for rebuilding and replacing components. The app lists their terms under **Help → Licenses and sources**. The [release notices](../studio/release/THIRD-PARTY.txt) explain the rights to modify the combined work for your own use and to reverse engineer it to debug those modifications.
