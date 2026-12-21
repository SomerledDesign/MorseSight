//! Tokenizes practice text into MorseSight playback symbols.

use crate::filename::{canonical_symbol, is_prosign};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub kind: TokenKind,
    pub symbol: String,
    pub display: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenKind {
    Char,
    Space,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenizeResult {
    pub tokens: Vec<Token>,
    pub skipped: Vec<String>,
}

pub fn tokenize(text: &str) -> TokenizeResult {
    crate::lesson::parse_lesson(text).into()
}

pub fn tokenize_plain(text: &str) -> TokenizeResult {
    let mut tokens = Vec::new();
    let mut skipped = Vec::new();
    let mut chars = text.chars().peekable();
    let mut pending_space = false;

    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut raw = String::from("<");
            let mut closed = false;
            while let Some(next) = chars.next() {
                raw.push(next);
                if next == '>' {
                    closed = true;
                    break;
                }
            }
            if !closed {
                skipped.push(raw);
                continue;
            }
            match canonical_symbol(&raw) {
                Some(symbol) if is_prosign(&symbol) => {
                    if pending_space && !tokens.is_empty() {
                        tokens.push(space_token());
                    }
                    pending_space = false;
                    tokens.push(char_token(&symbol));
                }
                _ => skipped.push(raw),
            }
            continue;
        }

        if ch.is_whitespace() {
            pending_space = true;
            continue;
        }

        let raw = ch.to_string();
        match canonical_symbol(&raw) {
            Some(symbol) => {
                if pending_space && !tokens.is_empty() {
                    tokens.push(space_token());
                }
                pending_space = false;
                tokens.push(char_token(&symbol));
            }
            None => skipped.push(raw),
        }
    }

    TokenizeResult { tokens, skipped }
}

impl From<crate::lesson::LessonParse> for TokenizeResult {
    fn from(parsed: crate::lesson::LessonParse) -> Self {
        Self {
            tokens: parsed.tokens,
            skipped: parsed.skipped,
        }
    }
}

pub fn space_token() -> Token {
    Token {
        kind: TokenKind::Space,
        symbol: " ".into(),
        display: " ".into(),
    }
}

fn char_token(symbol: &str) -> Token {
    Token {
        kind: TokenKind::Char,
        symbol: symbol.to_string(),
        display: symbol.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbols(text: &str) -> Vec<String> {
        tokenize(text)
            .tokens
            .into_iter()
            .map(|t| t.symbol)
            .collect()
    }

    #[test]
    fn tokenizes_letters_and_collapses_spaces() {
        assert_eq!(symbols("cq  test"), vec!["C", "Q", " ", "T", "E", "S", "T"]);
    }

    #[test]
    fn tokenizes_punctuation_and_prosigns() {
        assert_eq!(
            symbols("HI? <BT> 73."),
            vec!["H", "I", "?", " ", "BT", " ", "7", "3", "."]
        );
        assert_eq!(symbols("<ar><AS>"), vec!["AR", "AS"]);
    }

    #[test]
    fn records_unknown_glyphs() {
        let result = tokenize("A@B <XX> C");
        assert_eq!(
            result.tokens.iter().map(|t| t.symbol.as_str()).collect::<Vec<_>>(),
            vec!["A", "B", " ", "C"]
        );
        assert_eq!(result.skipped, vec!["@", "<XX>"]);
    }

    #[test]
    fn ignores_leading_and_trailing_space() {
        assert_eq!(symbols("  A  "), vec!["A"]);
    }
}
