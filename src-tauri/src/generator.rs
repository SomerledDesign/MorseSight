//! Weighted Koch-style group generator.

use crate::filename::canonical_symbol;
use rand::Rng;
use std::collections::HashSet;

pub const TROUBLE_WEIGHT: u32 = 3;
pub const NORMAL_WEIGHT: u32 = 1;

#[derive(Debug, Clone)]
struct WeightedSymbol {
    symbol: String,
    weight: u32,
}

pub fn generate_groups(
    active: &[String],
    trouble: &[String],
    group_count: usize,
    group_size: usize,
    rng: &mut impl Rng,
) -> Result<String, String> {
    let pool = weighted_pool(active, trouble)?;
    let group_count = group_count.clamp(1, 24);
    let group_size = group_size.clamp(1, 12);

    let mut groups = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        let mut group = String::new();
        for _ in 0..group_size {
            group.push_str(&format_group_symbol(&pick(&pool, rng)));
        }
        groups.push(group);
    }
    Ok(groups.join(" "))
}

fn weighted_pool(active: &[String], trouble: &[String]) -> Result<Vec<WeightedSymbol>, String> {
    let trouble_set: HashSet<String> = trouble
        .iter()
        .filter_map(|s| canonical_symbol(s))
        .collect();

    let mut pool = Vec::new();
    let mut seen = HashSet::new();
    for raw in active {
        let Some(symbol) = canonical_symbol(raw) else {
            continue;
        };
        if !seen.insert(symbol.clone()) {
            continue;
        }
        let weight = if trouble_set.contains(&symbol) {
            TROUBLE_WEIGHT
        } else {
            NORMAL_WEIGHT
        };
        pool.push(WeightedSymbol { symbol, weight });
    }

    if pool.is_empty() {
        return Err("Select at least one known character before generating a group.".into());
    }
    Ok(pool)
}

fn format_group_symbol(symbol: &str) -> String {
    if crate::filename::is_prosign(symbol) {
        format!("<{symbol}>")
    } else {
        symbol.to_string()
    }
}

fn pick(pool: &[WeightedSymbol], rng: &mut impl Rng) -> String {
    let total: u32 = pool.iter().map(|item| item.weight).sum();
    let mut ticket = rng.gen_range(0..total);
    for item in pool {
        if ticket < item.weight {
            return item.symbol.clone();
        }
        ticket -= item.weight;
    }
    pool[0].symbol.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn generates_only_active_characters() {
        let mut rng = StdRng::seed_from_u64(7);
        let text = generate_groups(
            &["A".into(), "N".into()],
            &[],
            4,
            5,
            &mut rng,
        )
        .unwrap();
        let groups: Vec<&str> = text.split(' ').collect();
        assert_eq!(groups.len(), 4);
        assert!(groups.iter().all(|g| g.len() == 5));
        assert!(text.chars().all(|c| c == 'A' || c == 'N' || c == ' '));
    }

    #[test]
    fn rejects_empty_active_set() {
        let mut rng = StdRng::seed_from_u64(1);
        let err = generate_groups(&[], &["A".into()], 3, 5, &mut rng).unwrap_err();
        assert!(err.contains("known character"));
    }

    #[test]
    fn weights_trouble_characters_higher() {
        let mut rng = StdRng::seed_from_u64(42);
        let mut trouble_hits = 0usize;
        let mut other_hits = 0usize;
        for _ in 0..400 {
            let text = generate_groups(
                &["A".into(), "B".into()],
                &["A".into()],
                1,
                8,
                &mut rng,
            )
            .unwrap();
            for ch in text.chars() {
                if ch == 'A' {
                    trouble_hits += 1;
                } else if ch == 'B' {
                    other_hits += 1;
                }
            }
        }
        assert!(
            trouble_hits > other_hits,
            "expected trouble weighting to prefer A, got A={trouble_hits} B={other_hits}"
        );
        let ratio = trouble_hits as f64 / other_hits as f64;
        assert!(
            ratio > 1.8,
            "expected roughly 3:1 weighting, got ratio {ratio:.2}"
        );
    }

    #[test]
    fn ignores_trouble_flags_outside_the_active_set() {
        let mut rng = StdRng::seed_from_u64(9);
        let text = generate_groups(&["K".into()], &["Q".into()], 2, 3, &mut rng).unwrap();
        assert_eq!(text, "KKK KKK");
    }

    #[test]
    fn emits_prosigns_as_angle_tokens() {
        let mut rng = StdRng::seed_from_u64(3);
        let text = generate_groups(&["HH".into(), "BT".into()], &[], 2, 3, &mut rng).unwrap();
        assert!(text.contains("<HH>") || text.contains("<BT>"));
        assert!(!text.replace("<HH>", "").replace("<BT>", "").contains('H'));
        let tokens = crate::tokenizer::tokenize(&text);
        assert!(tokens.tokens.iter().any(|token| token.symbol == "HH" || token.symbol == "BT"));
        assert!(tokens.skipped.is_empty());
    }
}
