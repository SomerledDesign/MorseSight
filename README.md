# MorseSight

Phase 1 desktop trainer for Morse code (CW). MorseSight pairs a visual glyph with a simultaneous 700 Hz CW clip so the eye and ear learn the same character together.

This is a native **Tauri v2 + Rust** application with a Vite + TypeScript frontend. It is not a web app.

## What Phase 1 includes

- Matte-black 1280×720 video stage that blends with the black-background MP4 clips
- Configurable MorseSight media root, speed-pack discovery (`20wpm`, `25wpm`, …), and `flash/` detection
- 44-character base rack: `A–Z`, `0–9`, `/ ? . ,`, and overlined prosigns `BT AS HH AR`, each labeled with spoken syllables such as `dah-di-dah`
- Stage readout shows `SOUND` syllables during playback, never visual dots or dashes
- Queue window with typing, paste, `.txt` load, drag-and-drop, and weighted **Generate Group**
- Sequential playback with `Space` start/pause, `R` replay, `L` Luka flash toggle, write-gap slider, and `Tab` focus mode
- Initial-phase character highlight that can be turned off so the ear does the work
- Dockable Training Box under the character rack, with starter Koch lessons
- PGN-style lesson tags such as `[Help = "K is dah-di-dah."]`, shown in the Help bar and never sent as CW

## Media folder convention

The Windows and macOS beta builds ship with the full 20 WPM pack already inside the app: 49 CW clips and 44 Luka flash clips. Leave **MEDIA ROOT** unset and MorseSight loads that bundled pack automatically.

Power users can still point **MEDIA ROOT** at a custom folder that contains the speed packs:

```text
MorseSight/
  20wpm/
    morse_A.mp4
    morse_B.mp4
    …
    morse_slash.mp4
    morse_question.mp4
    morse_period.mp4
    morse_comma.mp4
    morse_BT.mp4
    morse_AR.mp4
    flash/
      morse_A.mp4
      …
  25wpm/
  30wpm/
```

Filename mapping:

| Character | File |
| --- | --- |
| `A` … `Z`, `0` … `9` | `morse_A.mp4` … `morse_9.mp4` |
| `/` | `morse_slash.mp4` |
| `?` | `morse_question.mp4` |
| `.` | `morse_period.mp4` |
| `,` | `morse_comma.mp4` |
| `<BT>` `<AS>` `<HH>` `<AR>` | `morse_BT.mp4` `morse_AS.mp4` `morse_HH.mp4` `morse_AR.mp4` |

CW-only packs may also include `KN`, `SK`, `BK`, `KA`, and `SOS`. Flash / Luka packs cover the 44 base characters.

The bundled pack lives at `src-tauri/resources/media/20wpm/`. If that pack is missing, MorseSight falls back to the tiny demo clips for `A`.

Custom lessons still load from `<media_root>/tutorials/` when a media root is selected.

## macOS requirements

1. Install Xcode Command Line Tools:

```bash
xcode-select --install
```

2. Install Rust:

```bash
curl --proto '=https' --tlsv1.2 https://sh.rustup.rs -sSf | sh
```

3. Install Node.js LTS from [https://nodejs.org](https://nodejs.org).

## Run on macOS

From the repository root:

```bash
npm install
npm run tauri dev
```

That starts the Vite frontend and opens the native MorseSight window.

## Build a macOS app

```bash
npm install
npm run tauri build
```

The `.app` / `.dmg` artifacts are written under `src-tauri/target/release/bundle/`.

## Windows and macOS beta installers

GitHub Actions builds the installers from `.github/workflows/release.yml` in [SomerledDesign/MorseSight](https://github.com/SomerledDesign/MorseSight):

- Run the **Release** workflow manually (`workflow_dispatch`) to download the Windows `setup.exe` / `.msi` and the macOS `.dmg` from the Actions artifacts.
- Push a `v*` tag to publish a GitHub Release with those installers. Tags containing `-alpha`, `-beta`, or `-rc`, such as `v0.1.0-alpha.1`, are marked as prereleases.

Windows builds produce an NSIS `setup.exe` and an `.msi`. macOS builds produce a `.dmg`. The 20 WPM base and Luka flash clips are bundled inside the app. On Windows, if SmartScreen appears, click **More info**, then **Run anyway**.

## Frontend and Rust checks

```bash
npm run build
cd src-tauri
cargo check
cargo test
cargo build
```

`cargo test` covers the filename mapper, tokenizer, weighted group generator, media-folder discovery, lesson tags, and spoken CW syllables.

## Controls

| Input | Action |
| --- | --- |
| Click a rack key | Audition that character immediately |
| Shift-click a rack key | Arm / disarm it as a known character |
| Right-click a rack key | Toggle the hard / trouble flag |
| **GENERATE GROUP** | Build randomized groups from armed characters; hard characters are weighted higher |
| `Space` | Start / pause queue playback when the text box is not focused |
| `R` | Replay the current character |
| `L` | Toggle Luka `flash/` clips versus CW-only clips |
| Write-gap slider | Extra silence between characters, in milliseconds |
| **INITIAL HIGHLIGHT** | Highlight the playing character in the queue only while enabled |
| `Tab` | Collapse or restore the chrome for distraction-free watching |
| `Cmd+V` | Paste practice text |
| Drop a `.txt` file | Load it into the queue |
| Drop a folder | Use it as the media root |

Prosigns in typed or loaded text use token syntax: `<BT>`, `<AR>`, `<AS>`, `<HH>`. Spaces are inter-word pauses.

## Training file syntax

Starter lessons live in `tutorials/`. You can also drop your own `.txt` files into `<media_root>/tutorials/`.

Use chess PGN-style tags. Tag names are case-insensitive, and `=` is optional:

```text
[Title = "Koch Lesson 1 — K & M"]
[Author = "MorseSight"]
[Chars = "K, M"]
[Mode = "flash"]
[Gap = "400"]
[Help = "Focus on K (dah-di-dah) and M (dah-dah). Listen to the rhythm without counting."]
[Note = "Any non-sent author note"]

KM MK
[Help = "Now switching to longer groups..."]
KMK MKM
```

`[Title "Koch Lesson 1"]` and `[Help "Now switching to longer groups..."]` are also accepted. Unknown tags such as `[Date = "2026-12-20"]` stay metadata and are never sent. Multi-line help can still use `[help] ... [/help]`. When a help tag describes a sound, use spoken syllables such as `dit` / `dah` (`dah-di-dah`, `di-dah-dit`).

## Project layout

```text
src/                 Vite + TypeScript operator UI
src-tauri/           Rust backend, media commands, and Tauri config
src-tauri/resources/media/        Bundled 20 WPM CW and Luka flash pack
src-tauri/resources/demo-media/   Tiny fallback clips for A
tutorials/           Starter Koch lesson .txt files
```

The Rust side owns media-root persistence, speed/flash discovery, clip path resolution, tokenization, and weighted group generation. The frontend owns the instrument UI and sequential `<video>` playback. Local MP4s are served through Tauri’s asset protocol after the selected media root is allowed at runtime.
