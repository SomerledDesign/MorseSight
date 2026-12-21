//! Spoken CW syllables. Visual dots and dashes are never shown in the UI.

#[cfg(test)]
use crate::filename::all_cw_symbols;

/// Convert a Morse element string into spoken syllables.
///
/// A dot is `dit` when it is the final element and `di` when another element
/// follows. A dash is always `dah`. Elements are joined with hyphens.
#[cfg_attr(not(test), allow(dead_code))]
pub fn spoken_from_pattern(pattern: &str) -> String {
    let elements: Vec<char> = pattern.chars().filter(|ch| *ch == '.' || *ch == '-').collect();
    elements
        .iter()
        .enumerate()
        .map(|(index, element)| match element {
            '-' => "dah",
            '.' if index + 1 == elements.len() => "dit",
            '.' => "di",
            _ => "",
        })
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn spoken_for(symbol: &str) -> Option<String> {
    pattern_for(symbol).map(spoken_from_pattern)
}

#[cfg_attr(not(test), allow(dead_code))]
fn pattern_for(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "A" => ".-",
        "B" => "-...",
        "C" => "-.-.",
        "D" => "-..",
        "E" => ".",
        "F" => "..-.",
        "G" => "--.",
        "H" => "....",
        "I" => "..",
        "J" => ".---",
        "K" => "-.-",
        "L" => ".-..",
        "M" => "--",
        "N" => "-.",
        "O" => "---",
        "P" => ".--.",
        "Q" => "--.-",
        "R" => ".-.",
        "S" => "...",
        "T" => "-",
        "U" => "..-",
        "V" => "...-",
        "W" => ".--",
        "X" => "-..-",
        "Y" => "-.--",
        "Z" => "--..",
        "0" => "-----",
        "1" => ".----",
        "2" => "..---",
        "3" => "...--",
        "4" => "....-",
        "5" => ".....",
        "6" => "-....",
        "7" => "--...",
        "8" => "---..",
        "9" => "----.",
        "/" => "-..-.",
        "?" => "..--..",
        "." => ".-.-.-",
        "," => "--..--",
        "BT" => "-...-",
        "AS" => ".-...",
        "HH" => "........",
        "AR" => ".-.-.",
        "KN" => "-.--.",
        "SK" => "...-.-",
        "BK" => "-...-.-",
        "KA" => "-.-.-",
        "SOS" => "...---...",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    #[test]
    fn spoken_rule_matches_koch_examples() {
        assert_eq!(spoken_for("E").as_deref(), Some("dit"));
        assert_eq!(spoken_for("A").as_deref(), Some("di-dah"));
        assert_eq!(spoken_for("K").as_deref(), Some("dah-di-dah"));
        assert_eq!(spoken_for("M").as_deref(), Some("dah-dah"));
        assert_eq!(spoken_for("G").as_deref(), Some("dah-dah-dit"));
        assert_eq!(spoken_for("R").as_deref(), Some("di-dah-dit"));
        assert_eq!(spoken_for("T").as_deref(), Some("dah"));
        assert_eq!(spoken_for("0").as_deref(), Some("dah-dah-dah-dah-dah"));
        assert_eq!(spoken_for("5").as_deref(), Some("di-di-di-di-dit"));
        assert_eq!(spoken_for("BT").as_deref(), Some("dah-di-di-di-dah"));
        assert_eq!(spoken_for("AR").as_deref(), Some("di-dah-di-dah-dit"));
        assert_eq!(spoken_for("AS").as_deref(), Some("di-dah-di-di-dit"));
        assert_eq!(
            spoken_for("HH").as_deref(),
            Some("di-di-di-di-di-di-di-dit")
        );
    }

    #[test]
    fn every_known_symbol_has_spoken_syllables() {
        for symbol in all_cw_symbols() {
            let spoken = spoken_for(symbol).unwrap_or_else(|| panic!("missing spoken form for {symbol}"));
            assert!(
                spoken.chars().all(|ch| ch.is_ascii_alphabetic() || ch == '-'),
                "{symbol} spoken form used a visual mark: {spoken}"
            );
            assert!(!spoken.contains("dot") && !spoken.contains("dash"));
            assert!(!spoken.is_empty());
        }
    }

    #[test]
    fn ui_sources_do_not_render_morse_dots_or_dashes() {
        let root = repo_root();
        let files = [
            "index.html",
            "src/main.ts",
            "src/morse.ts",
            "src/styles.css",
        ];
        for relative in files {
            let path = root.join(relative);
            let raw = fs::read_to_string(&path).unwrap_or_else(|err| {
                panic!("failed to read {}: {err}", path.display());
            });
            assert!(
                !raw.contains("patternFor"),
                "{relative} still renders Morse patterns"
            );
            assert!(
                !raw.contains("idle-glyph") && !raw.contains("·−") && !raw.contains("• —"),
                "{relative} still shows a Morse standby emblem"
            );
            assert!(
                !raw.contains("id=\"now-code\"") && !raw.contains(">CODE<"),
                "{relative} still shows the CODE readout"
            );
        }

        let morse = fs::read_to_string(root.join("src/morse.ts")).unwrap();
        assert!(
            !morse.contains("\".-\"") && !morse.contains("\"-.") && !morse.contains("pattern"),
            "src/morse.ts still stores visual Morse patterns"
        );
        assert!(morse.contains("spokenFor"), "src/morse.ts must export spokenFor");
        for symbol in all_cw_symbols() {
            let spoken = spoken_for(symbol).unwrap();
            assert!(
                frontend_spoken(&morse, symbol).as_deref() == Some(spoken.as_str()),
                "frontend spoken form for {symbol} did not match {spoken}"
            );
        }

        let html = fs::read_to_string(root.join("index.html")).unwrap();
        assert!(html.contains(">SOUND<"), "telemetry bar must label the SOUND cell");
        assert!(!html.contains(">NOW<"), "telemetry bar must not keep the NOW cell");

        let main = fs::read_to_string(root.join("src/main.ts")).unwrap();
        assert!(main.contains("spokenFor"), "playback UI must show spoken syllables");
    }

    fn frontend_spoken(source: &str, symbol: &str) -> Option<String> {
        let key = if symbol.chars().all(|ch| ch.is_ascii_alphabetic()) {
            format!("\n  {symbol}:")
        } else {
            format!("\n  \"{symbol}\":")
        };
        let start = source.find(&key)? + key.len();
        let rest = source[start..].trim_start();
        let inner = rest.strip_prefix('[')?.split(']').next()?;
        let elements: Vec<u8> = inner
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        if elements.is_empty() {
            return None;
        }
        Some(
            elements
                .iter()
                .enumerate()
                .map(|(index, element)| {
                    if *element == 1 {
                        "dah"
                    } else if index + 1 == elements.len() {
                        "dit"
                    } else {
                        "di"
                    }
                })
                .collect::<Vec<_>>()
                .join("-"),
        )
    }
}
