# MorseSight

MorseSight is a desktop Morse code (CW) trainer built with Tauri. It teaches the Koch method at 20 WPM, pairing each character on screen with its sound so you learn Morse by rhythm. Characters are always described with spoken syllables such as `dah-di-dah`, never as written dots and dashes.

More from Somerled Design, including electronics kits, at [shop.somerled.design](https://shop.somerled.design).

![MorseSight](docs/morsesight-screenshot.png)

*Lesson 11 paused on I, the new letter. I shows on the Big Screen, is highlighted in the Queue Window, and is lit with the amber spotlight ring on the Character Rack while it plays with the Luka flash voice.*

## What it does now (0.2.0-alpha.1)

- **43 Koch lessons.** Each lesson adds one character, starting with K and M and ending with the AR prosign. The 20 WPM CW clips and the Luka voice "flash" clips are bundled inside the app.
- **Listen-only practice with honor-system check-in.** After a practice run you rate how it felt (Keep Drilling, Getting Close, or Ready for Test), and that rating decides when the next lesson opens.
- **Keyboard Warm-up and Weighted Keyboard Test.** Type what you hear, including prosigns. Trouble characters come up more often, and the warm-up is an untimed way to get used to typing before your first graded test.
- **Operator profiles.** Several people can share one computer, each with their own progress, rank, XP, 10-minute daily goal, and streak.
- **Selective mode per character.** From Lesson 11 on, known characters play as plain CW while the new character (or any character you still struggle with) gets the Luka voice and a rack highlight.
- **Full-Screen Focus view.** Press `F` or click FOCUS to hide everything except the big screen.
- **Custom training files.** Lessons are plain `.txt` files with chess PGN-style tags, so you can write your own practice sets.

## Training files

Tags sit on their own lines and are never sent as CW. Tag names are not case sensitive, and the `=` and quotes are optional.

```text
[Title = "Koch Lesson 11: Add I"]
[Chars = "K, M, R, S, U, A, P, T, L, O, W, I"]
[Mode = "cw"]
[Flash Chars = "I"]
[Help = "Lesson 11 adds I (di-dit). Listen for its whole rhythm and name it as one sound."]

A I K R I T W I L
R M T I U O M A I M O I T K T
```

`[Mode = "cw"]` plays plain CW, and `[Mode = "flash"]` adds the Luka voice. `[Flash Chars]` and `[CW mode chars]` override the mode for individual characters, for example `[CW mode chars = K M J]` together with `[Flash mode chars = R Q]`. `[Help]` text appears in the Help bar at the point where it sits in the file. Prosigns are written as `<BT>`, `<AS>`, `<HH>`, and `<AR>`.

## Download

Installers for Windows and macOS are on the [Releases page](https://github.com/SomerledDesign/MorseSight/releases). MorseSight is still alpha software, so expect rough edges and changes between versions. On Windows, if SmartScreen appears, click **More info**, then **Run anyway**. On macOS, the alpha `.dmg` is not yet signed and notarized with Apple, so Gatekeeper may block `MorseSight.app` after you drag it into `/Applications` and say the app is damaged or cannot be verified. Run `xattr -cr /Applications/MorseSight.app` in Terminal to clear the quarantine flag. If macOS shows the unverified-developer prompt instead, open **System Settings -> Privacy & Security** and click **Open Anyway**.

## Build from source

You need Node.js LTS, Rust, and, on macOS, the Xcode Command Line Tools (`xcode-select --install`).

```bash
npm install
npm run tauri dev     # run the app in development
npm run tauri build   # build installers into src-tauri/target/release/bundle/
```

To run the checks:

```bash
npm run build
cd src-tauri
cargo test
```

## Custom media

Leave **MEDIA ROOT** unset and MorseSight uses the bundled 20 WPM pack (49 CW clips and 44 Luka flash clips). You can point **MEDIA ROOT** at your own folder of speed packs instead:

```text
MorseSight/
  20wpm/
    morse_A.mp4
    (one clip per character)
    flash/
      morse_A.mp4
      (one Luka clip per character)
  25wpm/
  30wpm/
```

Letters and digits use their own names, such as `morse_A.mp4`. Slash, question mark, period, and comma use `morse_slash.mp4`, `morse_question.mp4`, `morse_period.mp4`, and `morse_comma.mp4`. Prosigns use names such as `morse_BT.mp4`.

## Controls

| Input | Action |
| --- | --- |
| Click a rack key | Play that character |
| Shift click a rack key | Arm or disarm it for generated groups |
| Right click a rack key | Mark or unmark it as a trouble character |
| Option click a rack key | Turn the Luka spotlight on or off for that character |
| **GENERATE GROUP** | Build random groups from armed characters, with trouble characters weighted higher |
| `Space` | Start or pause queue playback |
| `R` | Replay the current character |
| `L` | Switch between Luka flash clips and CW-only clips |
| `F` or `Tab` | Enter or leave Full-Screen Focus view |
| Write-gap slider | Extra silence between characters, in milliseconds |
| Drop a `.txt` file | Load it into the queue |
