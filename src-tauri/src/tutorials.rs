//! Discovers bundled and user tutorial `.txt` lessons.

use crate::lesson::parse_lesson;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorialInfo {
    pub id: String,
    pub path: String,
    pub lesson: Option<u32>,
    pub title: String,
    pub chars: Vec<String>,
    pub source: String,
}

pub fn list_tutorials(bundled_dir: &Path, media_root: Option<&Path>) -> Vec<TutorialInfo> {
    let mut lessons = Vec::new();
    collect_dir(bundled_dir, "bundled", &mut lessons);
    if let Some(root) = media_root {
        collect_dir(&root.join("tutorials"), "media", &mut lessons);
    }
    lessons.sort_by(|a, b| match (a.lesson, b.lesson) {
        (Some(left), Some(right)) => left.cmp(&right).then(a.title.cmp(&b.title)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.title.cmp(&b.title),
    });
    lessons
}

pub fn bundled_tutorials_dir(resource_dir: Option<PathBuf>, manifest_dir: &Path) -> PathBuf {
    if let Some(resource_dir) = resource_dir {
        let bundled = resource_dir.join("tutorials");
        if bundled.is_dir() {
            return bundled;
        }
        let nested = resource_dir.join("resources").join("tutorials");
        if nested.is_dir() {
            return nested;
        }
    }
    let repo = manifest_dir.join("..").join("tutorials");
    if repo.is_dir() {
        return repo;
    }
    manifest_dir.join("resources").join("tutorials")
}

fn collect_dir(dir: &Path, source: &str, out: &mut Vec<TutorialInfo>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".txt") || lower.ends_with(".text")) {
            continue;
        }
        if let Some(info) = read_tutorial(&path, source) {
            if !out.iter().any(|existing| existing.path == info.path) {
                out.push(info);
            }
        }
    }
}

fn read_tutorial(path: &Path, source: &str) -> Option<TutorialInfo> {
    let raw = fs::read_to_string(path).ok()?;
    let parsed = parse_lesson(&raw);
    let file_name = path.file_name()?.to_string_lossy().into_owned();
    let lesson = parse_lesson_number(&file_name);
    let title = parsed.title.unwrap_or_else(|| {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or(file_name.clone())
    });
    Some(TutorialInfo {
        id: format!("{source}:{file_name}"),
        path: path.to_string_lossy().into_owned(),
        lesson,
        title,
        chars: parsed.chars,
        source: source.to_string(),
    })
}

fn parse_lesson_number(file_name: &str) -> Option<u32> {
    let digits: String = file_name
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_tutorials() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("tutorials")
    }

    #[test]
    fn loads_starter_koch_tutorials() {
        let dir = repo_tutorials();
        assert!(dir.is_dir(), "tutorials directory missing: {}", dir.display());
        let lessons = list_tutorials(&dir, None);
        assert_eq!(
            lessons.len(),
            43,
            "expected all 43 Koch lessons, got {}",
            lessons.len()
        );
        assert_eq!(lessons[0].lesson, Some(1));
        assert!(lessons[0].chars.contains(&"K".into()));
        assert!(lessons[0].chars.contains(&"M".into()));
        assert!(lessons.iter().any(|lesson| lesson.chars.contains(&"R".into())));
        assert!(lessons.iter().any(|lesson| lesson.chars.contains(&"BT".into())));
        assert!(lessons.iter().any(|lesson| lesson.chars.contains(&"AR".into())));
    }

    #[test]
    fn starter_help_uses_dit_dah_syllables() {
        let dir = repo_tutorials();
        let lessons = list_tutorials(&dir, None);
        for lesson in lessons {
            let raw = fs::read_to_string(&lesson.path).unwrap();
            let parsed = parse_lesson(&raw);
            assert!(
                !parsed.help_cues.is_empty(),
                "{} has no help cues",
                lesson.path
            );
            for cue in parsed.help_cues {
                let lower = cue.text.to_ascii_lowercase();
                assert!(
                    !lower.contains("dot") && !lower.contains("dash"),
                    "{} help used dot/dash wording: {}",
                    lesson.path,
                    cue.text
                );
            }
            assert!(
                parsed.tokens.iter().all(|token| {
                    token.symbol != "[" && !token.symbol.contains("help")
                }),
                "{} leaked directive text into CW tokens",
                lesson.path
            );
            assert!(
                raw.contains("[Title = \""),
                "{} should use PGN [Title = \"...\"] syntax",
                lesson.path
            );
            assert!(
                raw.contains("[Help = \""),
                "{} should use PGN [Help = \"...\"] syntax",
                lesson.path
            );
        }
    }

    #[test]
    fn discovers_user_tutorials_under_media_root() {
        let bundled = repo_tutorials();
        let media = tempfile::tempdir().unwrap();
        let user_dir = media.path().join("tutorials");
        fs::create_dir_all(&user_dir).unwrap();
        fs::write(
            user_dir.join("99-custom.txt"),
            "[Title = \"Custom extra\"]\n[Chars = \"A\"]\n[Help = \"A is di-dah.\"]\nA A\n",
        )
        .unwrap();
        let lessons = list_tutorials(&bundled, Some(media.path()));
        assert!(lessons.iter().any(|lesson| lesson.title == "Custom extra"));
        assert!(lessons.iter().any(|lesson| lesson.source == "media"));
    }
    #[test]
    fn koch_ladder_follows_koch_order() {
        let order = [
            "K", "M", "R", "S", "U", "A", "P", "T", "L", "O", "W", "I", ".", "N", "J", "E", "F",
            "0", "Y", ",", "V", "G", "5", "/", "Q", "9", "Z", "H", "3", "8", "B", "?", "4", "2",
            "7", "C", "1", "D", "6", "X", "BT", "AS", "HH", "AR",
        ];
        let lessons = list_tutorials(&repo_tutorials(), None);
        assert_eq!(lessons.len(), 43);
        for (index, lesson) in lessons.iter().enumerate() {
            let number = index as u32 + 1;
            assert_eq!(lesson.lesson, Some(number), "lesson order at {number}");
            let expected: Vec<String> = order[..index + 2].iter().map(|s| s.to_string()).collect();
            assert_eq!(lesson.chars, expected, "lesson {number} chars");
            let raw = fs::read_to_string(&lesson.path).unwrap();
            let parsed = parse_lesson(&raw);
            assert!(!parsed.tokens.is_empty(), "lesson {number} has no practice text");
            assert!(parsed.help_cues.len() >= 3, "lesson {number} needs opening, mid, and closing help");
            assert!(parsed.mode.is_some(), "lesson {number} has no mode");
            let expected_mode = if number <= 10 { "flash" } else { "cw" };
            assert_eq!(
                parsed.mode.as_deref(),
                Some(expected_mode),
                "lesson {number} should default to {expected_mode}"
            );
            assert!(parsed.gap_ms.is_some(), "lesson {number} has no gap");
            let introduced = order[index + 1];
            if number >= 11 {
                assert_eq!(
                    parsed.flash_chars,
                    vec![introduced.to_string()],
                    "lesson {number} should spotlight {introduced} with [Flash Chars]"
                );
            } else {
                assert!(parsed.flash_chars.is_empty(), "lesson {number} should not need [Flash Chars]");
            }
            let spoken = crate::spoken::spoken_for(introduced).unwrap();
            assert!(
                parsed.help_cues[0].text.contains(&spoken),
                "lesson {number} opening help should say {introduced} as {spoken}"
            );
            for cue in &parsed.help_cues {
                assert!(
                    !cue.text.contains(['•', '·', '—', '–']) && !cue.text.contains(".-") && !cue.text.contains("-.") && !cue.text.contains(".."),
                    "lesson {number} help has a visual mark: {}",
                    cue.text
                );
            }
            assert!(!lesson.title.contains(['—', '–']), "lesson {number} title has a dash");
        }
        assert_eq!(lessons[42].chars.len(), 44);
    }
}
