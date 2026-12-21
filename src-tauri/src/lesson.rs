//! PGN-style non-sent markup for tutorials and practice text.
//!
//! Bracketed tags such as `[Help = "..."]` are never emitted as CW.
//! Prosign tokens such as `<BT>` remain playable.

use crate::filename::canonical_symbol;
use crate::tokenizer::{tokenize_plain, Token};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelpCue {
    pub at_token: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonParse {
    pub tokens: Vec<Token>,
    pub skipped: Vec<String>,
    pub title: Option<String>,
    pub chars: Vec<String>,
    pub mode: Option<String>,
    pub gap_ms: Option<u32>,
    /// Characters forced to CW only, with no rack highlight.
    pub cw_chars: Vec<String>,
    /// Characters forced to Luka flash, with rack highlight.
    pub flash_chars: Vec<String>,
    pub help_cues: Vec<HelpCue>,
    pub meta: BTreeMap<String, String>,
}

pub fn parse_lesson(text: &str) -> LessonParse {
    let mut parse = LessonParse {
        tokens: Vec::new(),
        skipped: Vec::new(),
        title: None,
        chars: Vec::new(),
        mode: None,
        gap_ms: None,
        cw_chars: Vec::new(),
        flash_chars: Vec::new(),
        help_cues: Vec::new(),
        meta: BTreeMap::new(),
    };

    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        let trimmed = lines[index].trim();

        if trimmed.is_empty() || trimmed.starts_with('#') {
            index += 1;
            continue;
        }

        if let Some((body, consumed)) = read_help_block(trimmed, &lines, index) {
            push_help(&mut parse, body);
            index += consumed;
            continue;
        }

        if let Some(tag) = parse_pgn_tag(trimmed) {
            apply_tag(&mut parse, &tag.name, &tag.value);
            index += 1;
            continue;
        }

        if trimmed.starts_with('[') {
            // Unknown, legacy, or malformed directives stay non-sent.
            if let Some(body) = legacy_help_line(trimmed) {
                push_help(&mut parse, body);
            }
            index += 1;
            continue;
        }

        let plain = tokenize_plain(trimmed);
        parse.skipped.extend(plain.skipped);
        append_tokens(&mut parse.tokens, plain.tokens);
        index += 1;
    }

    parse
}

fn push_help(parse: &mut LessonParse, body: String) {
    let text = body.trim().to_string();
    if text.is_empty() {
        return;
    }
    parse.help_cues.push(HelpCue {
        at_token: parse.tokens.len(),
        text,
    });
}

fn apply_tag(parse: &mut LessonParse, name: &str, value: &str) {
    parse.meta.insert(name.to_string(), value.to_string());
    match name {
        "title" => {
            if !value.trim().is_empty() {
                parse.title = Some(value.trim().to_string());
            }
        }
        "chars" => parse.chars = parse_char_list(value),
        _ if selective_key(name) == Some(false) => {
            parse.cw_chars = parse_char_list(value);
            parse.flash_chars.retain(|symbol| !parse.cw_chars.contains(symbol));
        }
        _ if selective_key(name) == Some(true) => {
            parse.flash_chars = parse_char_list(value);
            parse.cw_chars.retain(|symbol| !parse.flash_chars.contains(symbol));
        }
        "mode" => parse.mode = parse_mode(value),
        "gap" => {
            parse.gap_ms = value.trim().parse::<u32>().ok().map(|ms| ms.clamp(0, 4000));
        }
        "help" => push_help(parse, value.to_string()),
        _ => {}
    }
}

fn append_tokens(dest: &mut Vec<Token>, incoming: Vec<Token>) {
    if incoming.is_empty() {
        return;
    }
    if !dest.is_empty()
        && dest.last().map(|token| token.kind != crate::tokenizer::TokenKind::Space) == Some(true)
        && incoming
            .first()
            .map(|token| token.kind != crate::tokenizer::TokenKind::Space)
            == Some(true)
    {
        dest.push(crate::tokenizer::space_token());
    }
    dest.extend(incoming);
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PgnTag {
    name: String,
    value: String,
}

fn parse_pgn_tag(line: &str) -> Option<PgnTag> {
    let chars: Vec<char> = line.chars().collect();
    if chars.len() < 2 || chars.first() != Some(&'[') || chars.last() != Some(&']') {
        return None;
    }
    let inner: Vec<char> = chars[1..chars.len() - 1].to_vec();

    // Find the first '=' or '"' that is not escaped. It ends the tag name.
    let mut split = None;
    let mut k = 0;
    while k < inner.len() {
        if inner[k] == '=' || inner[k] == '"' {
            split = Some(k);
            break;
        }
        k += 1;
    }

    let (name_chars, rest): (Vec<char>, Vec<char>) = match split {
        Some(k) => (inner[..k].to_vec(), inner[k..].to_vec()),
        None => {
            // No '=' and no quote: [Key Value] or [CW mode chars K M J].
            // Prefer a known multi word selective mode key, else the first word is the key.
            let text: String = inner.iter().collect();
            let words: Vec<&str> = text.split_whitespace().collect();
            if words.is_empty() {
                return None;
            }
            let mut taken = 1;
            for width in [3usize, 2] {
                if words.len() > width {
                    let candidate = words[..width].join(" ");
                    if selective_key(&candidate).is_some() {
                        taken = width;
                        break;
                    }
                }
            }
            let name = words[..taken].join(" ");
            let value = words[taken..].join(" ");
            if !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ' ')
            {
                return None;
            }
            return Some(PgnTag {
                name: name.to_ascii_lowercase(),
                value,
            });
        }
    };

    let name = name_chars.iter().collect::<String>().trim().to_ascii_lowercase();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ' ')
    {
        return None;
    }

    let mut rest = rest;
    if rest.first() == Some(&'=') {
        rest.remove(0);
    }
    let rest_text: String = rest.iter().collect();
    let rest_trim = rest_text.trim();
    if rest_trim.is_empty() {
        return None;
    }
    if !rest_trim.starts_with('"') {
        // Unquoted value, for example [CW mode chars = K M J].
        return Some(PgnTag {
            name,
            value: rest_trim.to_string(),
        });
    }

    // Quoted value with escapes, as in standard PGN.
    let quoted: Vec<char> = rest_trim.chars().collect();
    let mut value = String::new();
    let mut i = 1;
    while i < quoted.len() {
        match quoted[i] {
            '\\' if i + 1 < quoted.len() => {
                value.push(quoted[i + 1]);
                i += 2;
            }
            '"' => {
                let tail: String = quoted[i + 1..].iter().collect();
                if tail.trim().is_empty() {
                    return Some(PgnTag { name, value });
                }
                return None;
            }
            ch => {
                value.push(ch);
                i += 1;
            }
        }
    }
    None
}

/// Which selective list a tag name refers to: Some(true) for flash, Some(false) for CW.
fn selective_key(name: &str) -> Option<bool> {
    let key: String = name
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '_' && *ch != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    match key.as_str() {
        "cwchars" | "cwmodechars" => Some(false),
        "flashchars" | "flashmodechars" => Some(true),
        _ => None,
    }
}

#[allow(dead_code)]
fn skip_spaces(chars: &[char], i: &mut usize) {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
}

fn read_help_block(trimmed: &str, lines: &[&str], index: usize) -> Option<(String, usize)> {
    let lower = trimmed.to_ascii_lowercase();
    if lower == "[help]" || lower == "[help][/help]" {
        if lower == "[help][/help]" {
            return Some((String::new(), 1));
        }
        let mut body = Vec::new();
        let mut cursor = index + 1;
        while cursor < lines.len() {
            if lines[cursor].trim().eq_ignore_ascii_case("[/help]") {
                cursor += 1;
                break;
            }
            body.push(lines[cursor].trim_end());
            cursor += 1;
        }
        return Some((body.join("\n"), cursor - index));
    }

    if lower.starts_with("[help]") && lower.ends_with("[/help]") && !lower.contains('=') {
        let inner = &trimmed[6..trimmed.len() - 7];
        return Some((inner.trim().to_string(), 1));
    }

    None
}

fn legacy_help_line(trimmed: &str) -> Option<String> {
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("[help]") {
        return None;
    }
    let rest = trimmed[6..].trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest.to_string())
    }
}

const COMMA_MARK: &str = "\u{1}";

fn protect_comma_characters(rest: &str) -> String {
    let chars: Vec<char> = rest.chars().collect();
    let mut out = String::new();
    let mut expect_entry = true;
    for (index, ch) in chars.iter().enumerate() {
        if ch.is_whitespace() {
            out.push(*ch);
            continue;
        }
        if *ch == ',' {
            let next_ends_entry = chars
                .get(index + 1)
                .map(|next| *next == ',' || next.is_whitespace())
                .unwrap_or(true);
            if expect_entry && next_ends_entry {
                out.push_str(COMMA_MARK);
                expect_entry = false;
            } else {
                out.push(',');
                expect_entry = true;
            }
            continue;
        }
        out.push(*ch);
        expect_entry = false;
    }
    out
}

fn parse_char_list(rest: &str) -> Vec<String> {
    let mut chars = Vec::new();
    // Commas normally separate entries, but the comma is also a Koch character.
    // In "Y, ,, V" the comma that follows a separator comma is the character itself.
    let protected = protect_comma_characters(rest);
    for part in protected.split(|ch: char| ch == ',' || ch.is_whitespace()) {
        let part = if part == COMMA_MARK { "," } else { part };
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(symbol) = canonical_symbol(part) {
            if !chars.contains(&symbol) {
                chars.push(symbol);
            }
            continue;
        }
        let upper = part.to_ascii_uppercase();
        let mut offset = 0;
        while offset < upper.len() {
            let remain = &upper[offset..];
            let mut matched = None;
            for width in [3usize, 2, 1] {
                if remain.len() >= width {
                    let candidate = &remain[..width];
                    if let Some(symbol) = canonical_symbol(candidate) {
                        matched = Some((symbol, width));
                        break;
                    }
                }
            }
            if let Some((symbol, width)) = matched {
                if !chars.contains(&symbol) {
                    chars.push(symbol);
                }
                offset += width;
            } else {
                offset += 1;
            }
        }
    }
    chars
}

fn parse_mode(rest: &str) -> Option<String> {
    // Forgiving: case-insensitive, and spaces, hyphens, and underscores are ignored,
    // so "CW", "cw only", "CW-Only", "cw_only", and "cwonly" all mean CW only.
    let normalized: String = rest
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-' && *ch != '_')
        .collect::<String>()
        .to_ascii_lowercase();
    match normalized.as_str() {
        "flash" | "luka" | "lukaflash" => Some("flash".into()),
        "cw" | "cwonly" => Some("cw".into()),
        _ => None,
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn help_at(cues: &[HelpCue], token_index: usize) -> Option<&str> {
    cues.iter()
        .rev()
        .find(|cue| cue.at_token <= token_index)
        .map(|cue| cue.text.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbols(text: &str) -> Vec<String> {
        parse_lesson(text)
            .tokens
            .into_iter()
            .map(|token| token.symbol)
            .collect()
    }

    #[test]
    fn parses_pgn_equals_and_space_forms() {
        let parsed = parse_lesson(
            "[Title = \"Koch Lesson 1 — K & M\"]\n[Author \"MorseSight\"]\n[Chars = \"K, M\"]\n[Mode = \"flash\"]\n[Gap = \"400\"]\nKM",
        );
        assert_eq!(parsed.title.as_deref(), Some("Koch Lesson 1 — K & M"));
        assert_eq!(parsed.chars, vec!["K", "M"]);
        assert_eq!(parsed.mode.as_deref(), Some("flash"));
        assert_eq!(parsed.gap_ms, Some(400));
        assert_eq!(parsed.meta.get("author").map(String::as_str), Some("MorseSight"));
        assert_eq!(symbols("[Title = \"X\"]\nKM"), vec!["K", "M"]);
    }

    #[test]
    fn tag_names_are_case_insensitive() {
        let parsed = parse_lesson("[HELP = \"Focus on K.\"]\n[help \"Keep going.\"]\nKK");
        assert_eq!(parsed.help_cues.len(), 2);
        assert_eq!(parsed.help_cues[0].text, "Focus on K.");
        assert_eq!(parsed.help_cues[1].text, "Keep going.");
    }

    #[test]
    fn unknown_pgn_tags_are_never_sent() {
        let parsed = parse_lesson(
            "[Author = \"John Jones\"]\n[Date = \"2026-12-20\"]\n[Level = \"1\"]\nK <BT> M",
        );
        assert_eq!(
            parsed.tokens.iter().map(|t| t.symbol.as_str()).collect::<Vec<_>>(),
            vec!["K", " ", "BT", " ", "M"]
        );
        assert_eq!(parsed.meta.get("author").map(String::as_str), Some("John Jones"));
        assert_eq!(parsed.meta.get("date").map(String::as_str), Some("2026-12-20"));
        assert!(parsed.skipped.is_empty());
    }

    #[test]
    fn inline_mid_file_help_updates_cue_order() {
        let parsed = parse_lesson(
            "[Help = \"intro\"]\nKK\n[Help = \"Now switching to longer groups...\"]\nMM\n[Help \"wrap up\"]\n",
        );
        assert_eq!(parsed.help_cues[0].at_token, 0);
        assert_eq!(parsed.help_cues[1].at_token, 2);
        assert_eq!(parsed.help_cues[2].at_token, 5);
        assert_eq!(help_at(&parsed.help_cues, 0), Some("intro"));
        assert_eq!(
            help_at(&parsed.help_cues, 2),
            Some("Now switching to longer groups...")
        );
        assert_eq!(help_at(&parsed.help_cues, 5), Some("wrap up"));
        assert_eq!(help_at(&parsed.help_cues, parsed.tokens.len()), Some("wrap up"));
        assert_eq!(
            parsed.tokens.iter().map(|t| t.symbol.as_str()).collect::<Vec<_>>(),
            vec!["K", "K", " ", "M", "M"]
        );
    }

    #[test]
    fn escaped_quotes_inside_strings() {
        let parsed = parse_lesson("[Help = \"Say \\\"dah-di-dah\\\" for K.\"]\nK");
        assert_eq!(parsed.help_cues[0].text, "Say \"dah-di-dah\" for K.");
        assert_eq!(symbols("[Help = \"Say \\\"dah-di-dah\\\" for K.\"]\nK"), vec!["K"]);
    }

    #[test]
    fn help_blocks_remain_supported() {
        let parsed = parse_lesson("[help]\nK is dah-di-dah.\nM is dah-dah.\n[/help]\nKM\n[help]R is di-dah-dit.[/help]\nR");
        assert_eq!(parsed.help_cues[0].text, "K is dah-di-dah.\nM is dah-dah.");
        assert_eq!(parsed.help_cues[1].text, "R is di-dah-dit.");
        assert_eq!(
            parsed.tokens.iter().map(|t| t.symbol.as_str()).collect::<Vec<_>>(),
            vec!["K", "M", " ", "R"]
        );
    }

    #[test]
    fn help_and_metadata_are_never_sent() {
        let parsed = parse_lesson(
            "[Help = \"K is dah-di-dah.\"]\nKM MK\n[Note = \"author aside\"]\n# comment\nMM",
        );
        assert_eq!(
            parsed.tokens.iter().map(|t| t.symbol.as_str()).collect::<Vec<_>>(),
            vec!["K", "M", " ", "M", "K", " ", "M", "M"]
        );
        assert!(parsed.skipped.is_empty());
    }
    #[test]
    fn forgiving_mode_values_select_cw_only_or_flash() {
        for value in ["cw", "CW", "cw only", "CW Only", "cw-only", "CW-ONLY", "cw_only", "cwonly", "CWONLY"] {
            let text = format!("[Mode = \"{}\"]\nKM", value);
            assert_eq!(parse_lesson(&text).mode.as_deref(), Some("cw"), "mode {value}");
        }
        for value in ["flash", "FLASH", "luka", "Luka", "luka flash", "Luka Flash", "luka-flash", "luka_flash"] {
            let text = format!("[Mode \"{}\"]\nKM", value);
            assert_eq!(parse_lesson(&text).mode.as_deref(), Some("flash"), "mode {value}");
        }
        assert_eq!(parse_lesson("[Mode = \"party\"]\nKM").mode, None);
    }

    #[test]
    fn chars_list_keeps_the_comma_character() {
        let parsed = parse_lesson("[Chars = \"K, M, ., Y, ,, V\"]\nKM");
        assert_eq!(parsed.chars, vec!["K", "M", ".", "Y", ",", "V"]);
        let parsed = parse_lesson("[Chars = \",, K\"]\nK");
        assert_eq!(parsed.chars, vec![",", "K"]);
    }
}

#[cfg(test)]
mod selective_tests {
    use super::*;

    fn v(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn unquoted_cw_mode_chars_and_quoted_flash_mode_chars() {
        let parsed = parse_lesson("[CW mode chars = K M J]\n[Flash mode chars = \"R Q\"]\nKM RQ");
        assert_eq!(parsed.cw_chars, v(&["K", "M", "J"]));
        assert_eq!(parsed.flash_chars, v(&["R", "Q"]));
        assert_eq!(
            parsed.tokens.iter().map(|t| t.symbol.as_str()).collect::<Vec<_>>(),
            vec!["K", "M", " ", "R", "Q"]
        );
    }

    #[test]
    fn selective_tags_without_equals_or_quotes() {
        let parsed = parse_lesson("[CW mode chars K M J]\n[Flash mode chars R Q]\nKM");
        assert_eq!(parsed.cw_chars, v(&["K", "M", "J"]));
        assert_eq!(parsed.flash_chars, v(&["R", "Q"]));
        let parsed = parse_lesson("[Flash Chars Q]\nQ");
        assert_eq!(parsed.flash_chars, v(&["Q"]));
    }

    #[test]
    fn selective_key_aliases_are_case_insensitive() {
        for key in [
            "CW mode chars", "cw chars", "CWChars", "cw_chars", "cw-chars", "CW_Mode_Chars", "cw-mode-chars",
        ] {
            let parsed = parse_lesson(&format!("[{key} = \"K, M\"]\nKM"));
            assert_eq!(parsed.cw_chars, v(&["K", "M"]), "key {key}");
        }
        for key in [
            "Flash mode chars", "FLASH CHARS", "FlashChars", "flash_chars", "flash-chars",
            "flash_mode_chars", "Flash-Mode-Chars",
        ] {
            let parsed = parse_lesson(&format!("[{key} \"R Q\"]\nRQ"));
            assert_eq!(parsed.flash_chars, v(&["R", "Q"]), "key {key}");
        }
    }

    #[test]
    fn flash_chars_keeps_the_comma_character() {
        let parsed = parse_lesson("[Flash Chars = \",\"]\n,");
        assert_eq!(parsed.flash_chars, v(&[","]));
        let parsed = parse_lesson("[CW Chars = \"Y, ,, V\"]\nY");
        assert_eq!(parsed.cw_chars, v(&["Y", ",", "V"]));
    }

    #[test]
    fn later_selective_tag_wins_for_a_character() {
        let parsed = parse_lesson("[Flash Chars = \"R Q\"]\n[CW Chars = \"Q\"]\nRQ");
        assert_eq!(parsed.flash_chars, v(&["R"]));
        assert_eq!(parsed.cw_chars, v(&["Q"]));
    }

    #[test]
    fn quoted_tags_still_parse_as_before() {
        let parsed = parse_lesson("[Title = \"Koch Lesson 1: K & M\"]\n[Author \"MorseSight\"]\n[Mode = \"cw only\"]\nKM");
        assert_eq!(parsed.title.as_deref(), Some("Koch Lesson 1: K & M"));
        assert_eq!(parsed.meta.get("author").map(String::as_str), Some("MorseSight"));
        assert_eq!(parsed.mode.as_deref(), Some("cw"));
        let parsed = parse_lesson("[help]\nK is dah-di-dah.\n[/help]\nK");
        assert_eq!(parsed.help_cues.len(), 1);
    }
}
