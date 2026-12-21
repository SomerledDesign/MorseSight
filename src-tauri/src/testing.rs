//! Keyboard warm up and weighted Keyboard Test for Koch lessons.
//!
//! Scoring is deliberately transparent:
//!
//! | Answer                         | Credit |
//! |--------------------------------|--------|
//! | single key, correct, <= 2.0 s  | 1.00   |
//! | single key, correct, > 2.0 s   | 0.75   |
//! | prosign, correct, <= 3.5 s     | 1.00   |
//! | prosign, correct, > 3.5 s      | 0.90   |
//! | wrong, skipped, or timed out   | 0.00   |
//!
//! Each single key item weighs 1.0 and each prosign item weighs 0.85, so the
//! harder two key prosign entry cannot sink a test unfairly:
//!
//! weighted score = sum(credit * weight) / sum(weight) * 100
//!
//! A test passes at 90 percent weighted score.

use crate::filename::{canonical_symbol, is_prosign};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(test)]
pub const TEST_LENGTH: usize = 25;
#[cfg(test)]
pub const WARMUP_LENGTH: usize = 10;
pub const PASS_THRESHOLD_PCT: f32 = 90.0;
pub const SINGLE_FULL_CREDIT_MS: u32 = 2000;
pub const PROSIGN_FULL_CREDIT_MS: u32 = 3500;
pub const SINGLE_SLOW_CREDIT: f32 = 0.75;
pub const PROSIGN_SLOW_CREDIT: f32 = 0.90;
pub const SINGLE_WEIGHT: f32 = 1.0;
pub const PROSIGN_WEIGHT: f32 = 0.85;
pub const NEW_CHAR_SHARE: f32 = 0.38;
pub const PASS_XP: u32 = 40;
pub const ATTEMPT_XP: u32 = 15;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestItem {
    pub expected: String,
    /// What the operator entered; None when skipped or timed out.
    pub answer: Option<String>,
    /// Milliseconds from the end of the clip until the answer was complete.
    pub latency_ms: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharStat {
    pub symbol: String,
    pub attempts: u32,
    pub correct: u32,
    pub misses: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Confusion {
    pub expected: String,
    pub answered: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemScore {
    pub expected: String,
    pub answer: Option<String>,
    pub latency_ms: u32,
    pub correct: bool,
    pub credit: f32,
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    pub weighted_score_pct: f32,
    pub raw_accuracy_pct: f32,
    pub passed: bool,
    pub total_items: u32,
    pub correct_items: u32,
    pub per_char: Vec<CharStat>,
    pub confusions: Vec<Confusion>,
    pub items: Vec<ItemScore>,
    pub xp_awarded: u32,
}

fn normalize(symbol: &str) -> Option<String> {
    canonical_symbol(symbol.trim())
}

pub fn credit_for(expected: &str, answer: Option<&str>, latency_ms: u32) -> (bool, f32) {
    let Some(answer) = answer.and_then(normalize) else {
        return (false, 0.0);
    };
    if answer != expected {
        return (false, 0.0);
    }
    let credit = if is_prosign(expected) {
        if latency_ms <= PROSIGN_FULL_CREDIT_MS { 1.0 } else { PROSIGN_SLOW_CREDIT }
    } else if latency_ms <= SINGLE_FULL_CREDIT_MS {
        1.0
    } else {
        SINGLE_SLOW_CREDIT
    };
    (true, credit)
}

pub fn weight_for(expected: &str) -> f32 {
    if is_prosign(expected) {
        PROSIGN_WEIGHT
    } else {
        SINGLE_WEIGHT
    }
}

fn round1(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

pub fn score_test(items: &[TestItem]) -> TestResult {
    let mut scored = Vec::with_capacity(items.len());
    let mut earned = 0.0f32;
    let mut possible = 0.0f32;
    let mut correct_items = 0u32;
    let mut per_char: BTreeMap<String, CharStat> = BTreeMap::new();
    let mut confusions: BTreeMap<(String, String), u32> = BTreeMap::new();

    for item in items {
        let Some(expected) = normalize(&item.expected) else {
            continue;
        };
        let answer = item.answer.as_deref().and_then(normalize);
        let (correct, credit) = credit_for(&expected, answer.as_deref(), item.latency_ms);
        let weight = weight_for(&expected);
        earned += credit * weight;
        possible += weight;
        if correct {
            correct_items += 1;
        }
        let stat = per_char.entry(expected.clone()).or_insert(CharStat {
            symbol: expected.clone(),
            attempts: 0,
            correct: 0,
            misses: 0,
        });
        stat.attempts += 1;
        if correct {
            stat.correct += 1;
        } else {
            stat.misses += 1;
            let answered = answer.clone().unwrap_or_else(|| "skip".into());
            *confusions.entry((expected.clone(), answered)).or_insert(0) += 1;
        }
        scored.push(ItemScore {
            expected,
            answer,
            latency_ms: item.latency_ms,
            correct,
            credit,
            weight,
        });
    }

    let total_items = scored.len() as u32;
    let weighted = if possible > 0.0 { earned / possible * 100.0 } else { 0.0 };
    let raw = if total_items > 0 {
        correct_items as f32 / total_items as f32 * 100.0
    } else {
        0.0
    };
    let passed = total_items > 0 && weighted + 1e-4 >= PASS_THRESHOLD_PCT;
    let mut confusions: Vec<Confusion> = confusions
        .into_iter()
        .map(|((expected, answered), count)| Confusion { expected, answered, count })
        .collect();
    confusions.sort_by(|a, b| b.count.cmp(&a.count).then(a.expected.cmp(&b.expected)));

    TestResult {
        weighted_score_pct: round1(weighted),
        raw_accuracy_pct: round1(raw),
        passed,
        total_items,
        correct_items,
        per_char: per_char.into_values().collect(),
        confusions,
        items: scored,
        xp_awarded: if passed { PASS_XP } else { ATTEMPT_XP },
    }
}

/// Build a balanced prompt list from the lesson characters.
///
/// About 38 percent of prompts are the newly introduced character(s). The rest
/// rotate through earlier characters, with characters the operator has missed
/// before appearing more often. No character repeats back to back when the set
/// has more than one character.
pub fn generate_sequence(
    chars: &[String],
    new_chars: &[String],
    weak: &BTreeMap<String, u32>,
    length: usize,
    seed: u64,
) -> Vec<String> {
    let mut pool: Vec<String> = Vec::new();
    for ch in chars {
        if let Some(symbol) = normalize(ch) {
            if !pool.contains(&symbol) {
                pool.push(symbol);
            }
        }
    }
    if pool.is_empty() || length == 0 {
        return Vec::new();
    }
    let mut rng = StdRng::seed_from_u64(seed);
    if pool.len() == 1 {
        return vec![pool[0].clone(); length];
    }
    let focus: Vec<String> = new_chars
        .iter()
        .filter_map(|ch| normalize(ch))
        .filter(|ch| pool.contains(ch))
        .collect();
    let others: Vec<String> = pool.iter().filter(|ch| !focus.contains(ch)).cloned().collect();

    let focus_count = if focus.is_empty() || others.is_empty() {
        0
    } else {
        ((length as f32 * NEW_CHAR_SHARE).round() as usize).clamp(1, length)
    };

    let mut out: Vec<String> = Vec::with_capacity(length);
    if focus_count == 0 {
        // No distinct new character: spread evenly across the pool.
        while out.len() < length {
            let mut round = pool.clone();
            round.shuffle(&mut rng);
            out.extend(round);
        }
    } else {
        for i in 0..focus_count {
            out.push(focus[i % focus.len()].clone());
        }
        // Earlier characters: each appears at least once if room allows, weak ones extra.
        let mut rest: Vec<String> = Vec::new();
        let remaining = length - focus_count;
        let mut cycle: Vec<String> = others.clone();
        cycle.shuffle(&mut rng);
        let mut index = 0;
        while rest.len() < remaining {
            if index > 0 && index % cycle.len() == 0 {
                cycle.shuffle(&mut rng);
            }
            let candidate = cycle[index % cycle.len()].clone();
            rest.push(candidate.clone());
            let extra = weak.get(&candidate).copied().unwrap_or(0).min(2) as usize;
            for _ in 0..extra {
                if rest.len() < remaining {
                    rest.push(candidate.clone());
                }
            }
            index += 1;
        }
        out.extend(rest);
    }
    out.truncate(length);
    spread(&mut out, &mut rng);
    out
}

/// Shuffle, then repair immediate repeats by swapping with a later item.
fn spread(items: &mut [String], rng: &mut StdRng) {
    items.shuffle(rng);
    for i in 1..items.len() {
        if items[i] != items[i - 1] {
            continue;
        }
        let swap = (i + 1..items.len())
            .chain(0..i.saturating_sub(1))
            .find(|&j| {
                items[j] != items[i]
                    && (j == 0 || items[j - 1] != items[i])
                    && (j + 1 >= items.len() || items[j + 1] != items[i] || j + 1 == i)
            });
        if let Some(j) = swap {
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(expected: &str, answer: Option<&str>, latency_ms: u32) -> TestItem {
        TestItem {
            expected: expected.into(),
            answer: answer.map(str::to_string),
            latency_ms,
        }
    }

    fn chars(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn single_key_fast_slow_and_miss() {
        assert_eq!(credit_for("K", Some("K"), 800), (true, 1.0));
        assert_eq!(credit_for("K", Some("k"), 2000), (true, 1.0));
        assert_eq!(credit_for("K", Some("K"), 2001), (true, 0.75));
        assert_eq!(credit_for("K", Some("R"), 500), (false, 0.0));
        assert_eq!(credit_for("K", None, 500), (false, 0.0));
    }

    #[test]
    fn prosigns_get_grace_window_and_lighter_weight() {
        assert_eq!(credit_for("BT", Some("BT"), 3400), (true, 1.0));
        assert_eq!(credit_for("BT", Some("<BT>"), 3500), (true, 1.0));
        assert_eq!(credit_for("AR", Some("AR"), 6000), (true, 0.9));
        assert_eq!(weight_for("AR"), 0.85);
        assert_eq!(weight_for("K"), 1.0);
    }

    #[test]
    fn weighted_score_and_threshold() {
        // 25 fast correct single keys: 100 percent, pass.
        let perfect: Vec<TestItem> = (0..25).map(|_| item("K", Some("K"), 700)).collect();
        let result = score_test(&perfect);
        assert_eq!(result.weighted_score_pct, 100.0);
        assert!(result.passed);
        assert_eq!(result.xp_awarded, PASS_XP);

        // 23 correct of 25 = 92 percent raw; all fast: pass.
        let mut items: Vec<TestItem> = (0..23).map(|_| item("M", Some("M"), 900)).collect();
        items.push(item("M", Some("K"), 900));
        items.push(item("K", None, 0));
        let result = score_test(&items);
        assert_eq!(result.raw_accuracy_pct, 92.0);
        assert_eq!(result.weighted_score_pct, 92.0);
        assert!(result.passed);

        // Same accuracy but every correct answer was slow: 92 * 0.75 = 69, fail.
        let mut slow: Vec<TestItem> = (0..23).map(|_| item("M", Some("M"), 3200)).collect();
        slow.push(item("M", Some("K"), 900));
        slow.push(item("K", None, 0));
        let result = score_test(&slow);
        assert_eq!(result.raw_accuracy_pct, 92.0);
        assert_eq!(result.weighted_score_pct, 69.0);
        assert!(!result.passed);
        assert_eq!(result.xp_awarded, ATTEMPT_XP);
    }

    #[test]
    fn exactly_ninety_percent_passes() {
        // 18 fast correct + 2 misses = 90.0
        let mut items: Vec<TestItem> = (0..18).map(|_| item("R", Some("R"), 500)).collect();
        items.push(item("R", Some("S"), 500));
        items.push(item("S", Some("R"), 500));
        let result = score_test(&items);
        assert_eq!(result.weighted_score_pct, 90.0);
        assert!(result.passed);
    }

    #[test]
    fn prosign_weighting_softens_a_prosign_miss() {
        // 9 single keys correct, 1 prosign missed.
        let mut items: Vec<TestItem> = (0..9).map(|_| item("K", Some("K"), 500)).collect();
        items.push(item("BT", None, 0));
        let result = score_test(&items);
        // 9 / (9 + 0.85) = 91.4 percent, still a pass.
        assert_eq!(result.weighted_score_pct, 91.4);
        assert!(result.passed);
        assert_eq!(result.raw_accuracy_pct, 90.0);

        // Slow but correct prosign keeps 0.9 credit.
        let items = vec![item("BT", Some("BT"), 5000)];
        assert_eq!(score_test(&items).weighted_score_pct, 90.0);
    }

    #[test]
    fn records_misses_and_confusions() {
        let items = vec![
            item("K", Some("R"), 400),
            item("K", Some("R"), 400),
            item("M", None, 0),
            item("M", Some("M"), 400),
        ];
        let result = score_test(&items);
        assert_eq!(result.correct_items, 1);
        let k = result.per_char.iter().find(|c| c.symbol == "K").unwrap();
        assert_eq!(k.misses, 2);
        assert_eq!(result.confusions[0], Confusion { expected: "K".into(), answered: "R".into(), count: 2 });
        assert!(result.confusions.iter().any(|c| c.expected == "M" && c.answered == "skip"));
    }

    #[test]
    fn sequence_has_requested_length_and_only_lesson_chars() {
        let set = chars(&["K", "M", "R", "S", "U"]);
        let seq = generate_sequence(&set, &chars(&["U"]), &BTreeMap::new(), TEST_LENGTH, 7);
        assert_eq!(seq.len(), TEST_LENGTH);
        assert!(seq.iter().all(|s| set.contains(s)));
        let new_count = seq.iter().filter(|s| *s == "U").count();
        assert!((8..=11).contains(&new_count), "new char count {new_count}");
        for pair in seq.windows(2) {
            assert_ne!(pair[0], pair[1], "repeated back to back: {seq:?}");
        }
    }

    #[test]
    fn sequence_is_deterministic_for_a_seed_and_covers_earlier_chars() {
        let set = chars(&["K", "M", "R"]);
        let a = generate_sequence(&set, &chars(&["R"]), &BTreeMap::new(), TEST_LENGTH, 42);
        let b = generate_sequence(&set, &chars(&["R"]), &BTreeMap::new(), TEST_LENGTH, 42);
        assert_eq!(a, b);
        for ch in &set {
            assert!(a.contains(ch), "{ch} missing from {a:?}");
        }
    }

    #[test]
    fn lesson_one_spreads_both_characters_and_prosigns_are_valid() {
        let set = chars(&["K", "M"]);
        let seq = generate_sequence(&set, &chars(&["K", "M"]), &BTreeMap::new(), TEST_LENGTH, 3);
        let k = seq.iter().filter(|s| *s == "K").count();
        assert!((10..=15).contains(&k), "K count {k}");

        let set = chars(&["K", "M", "BT", "AR"]);
        let seq = generate_sequence(&set, &chars(&["AR"]), &BTreeMap::new(), WARMUP_LENGTH, 9);
        assert_eq!(seq.len(), WARMUP_LENGTH);
        assert!(seq.iter().all(|s| set.contains(s)));
    }

    #[test]
    fn weak_characters_appear_more_often() {
        let set = chars(&["K", "M", "R", "S", "U", "A", "P"]);
        let mut weak = BTreeMap::new();
        weak.insert("R".to_string(), 5);
        let mut with_weak = 0;
        let mut without = 0;
        for seed in 0..20 {
            with_weak += generate_sequence(&set, &chars(&["P"]), &weak, TEST_LENGTH, seed)
                .iter()
                .filter(|s| *s == "R")
                .count();
            without += generate_sequence(&set, &chars(&["P"]), &BTreeMap::new(), TEST_LENGTH, seed)
                .iter()
                .filter(|s| *s == "R")
                .count();
        }
        assert!(with_weak > without, "weak {with_weak} vs plain {without}");
    }
}
