//! Maps MorseSight symbols and prosign tokens onto clip filenames.

pub const BASE_SYMBOLS: &[&str] = &[
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "/", "?",
    ".", ",", "BT", "AS", "HH", "AR",
];

pub const EXTRA_PROSIGNS: &[&str] = &["KN", "SK", "BK", "KA", "SOS"];

pub fn all_cw_symbols() -> Vec<&'static str> {
    let mut symbols = BASE_SYMBOLS.to_vec();
    symbols.extend_from_slice(EXTRA_PROSIGNS);
    symbols
}

pub fn is_prosign(symbol: &str) -> bool {
    matches!(
        symbol,
        "BT" | "AS" | "HH" | "AR" | "KN" | "SK" | "BK" | "KA" | "SOS"
    )
}

pub fn is_base_symbol(symbol: &str) -> bool {
    BASE_SYMBOLS.contains(&symbol)
}

pub fn is_known_symbol(symbol: &str) -> bool {
    is_base_symbol(symbol) || EXTRA_PROSIGNS.contains(&symbol)
}

/// Canonicalize a user-facing token into a MorseSight symbol id.
pub fn canonical_symbol(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let unwrapped = trimmed
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(trimmed)
        .trim();

    if unwrapped.is_empty() {
        return None;
    }

    let upper = unwrapped.to_ascii_uppercase();
    if is_known_symbol(&upper) {
        return Some(upper);
    }

    match unwrapped {
        "/" | "?" | "." | "," => Some(unwrapped.to_string()),
        _ => None,
    }
}

/// Filename stem mapping used by the media packs.
pub fn filename_stem(symbol: &str) -> Option<&'static str> {
    match symbol {
        "/" => Some("slash"),
        "?" => Some("question"),
        "." => Some("period"),
        "," => Some("comma"),
        "A" => Some("A"),
        "B" => Some("B"),
        "C" => Some("C"),
        "D" => Some("D"),
        "E" => Some("E"),
        "F" => Some("F"),
        "G" => Some("G"),
        "H" => Some("H"),
        "I" => Some("I"),
        "J" => Some("J"),
        "K" => Some("K"),
        "L" => Some("L"),
        "M" => Some("M"),
        "N" => Some("N"),
        "O" => Some("O"),
        "P" => Some("P"),
        "Q" => Some("Q"),
        "R" => Some("R"),
        "S" => Some("S"),
        "T" => Some("T"),
        "U" => Some("U"),
        "V" => Some("V"),
        "W" => Some("W"),
        "X" => Some("X"),
        "Y" => Some("Y"),
        "Z" => Some("Z"),
        "0" => Some("0"),
        "1" => Some("1"),
        "2" => Some("2"),
        "3" => Some("3"),
        "4" => Some("4"),
        "5" => Some("5"),
        "6" => Some("6"),
        "7" => Some("7"),
        "8" => Some("8"),
        "9" => Some("9"),
        "BT" => Some("BT"),
        "AS" => Some("AS"),
        "HH" => Some("HH"),
        "AR" => Some("AR"),
        "KN" => Some("KN"),
        "SK" => Some("SK"),
        "BK" => Some("BK"),
        "KA" => Some("KA"),
        "SOS" => Some("SOS"),
        _ => None,
    }
}

pub fn clip_filename(symbol: &str) -> Option<String> {
    filename_stem(symbol).map(|stem| format!("morse_{stem}.mp4"))
}

pub fn symbol_from_filename(name: &str) -> Option<String> {
    let stem = name
        .strip_prefix("morse_")
        .and_then(|s| s.strip_suffix(".mp4"))?;
    match stem {
        "slash" => Some("/".into()),
        "question" => Some("?".into()),
        "period" => Some(".".into()),
        "comma" => Some(",".into()),
        other => canonical_symbol(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_letters_digits_and_punctuation() {
        assert_eq!(clip_filename("A").as_deref(), Some("morse_A.mp4"));
        assert_eq!(clip_filename("z").as_deref(), None);
        assert_eq!(
            clip_filename(&canonical_symbol("z").unwrap()).as_deref(),
            Some("morse_Z.mp4")
        );
        assert_eq!(clip_filename("/").as_deref(), Some("morse_slash.mp4"));
        assert_eq!(clip_filename("?").as_deref(), Some("morse_question.mp4"));
        assert_eq!(clip_filename(".").as_deref(), Some("morse_period.mp4"));
        assert_eq!(clip_filename(",").as_deref(), Some("morse_comma.mp4"));
    }

    #[test]
    fn maps_prosign_tokens() {
        assert_eq!(
            clip_filename(&canonical_symbol("<BT>").unwrap()).as_deref(),
            Some("morse_BT.mp4")
        );
        assert_eq!(
            clip_filename(&canonical_symbol("<ar>").unwrap()).as_deref(),
            Some("morse_AR.mp4")
        );
        assert_eq!(clip_filename("SOS").as_deref(), Some("morse_SOS.mp4"));
        assert_eq!(canonical_symbol("<KN>").as_deref(), Some("KN"));
    }

    #[test]
    fn reverse_maps_filenames() {
        assert_eq!(symbol_from_filename("morse_slash.mp4").as_deref(), Some("/"));
        assert_eq!(symbol_from_filename("morse_BT.mp4").as_deref(), Some("BT"));
        assert_eq!(symbol_from_filename("morse_7.mp4").as_deref(), Some("7"));
        assert_eq!(symbol_from_filename("readme.txt"), None);
    }

    #[test]
    fn base_rack_has_forty_four_characters() {
        assert_eq!(BASE_SYMBOLS.len(), 44);
        assert_eq!(all_cw_symbols().len(), 49);
    }
}
