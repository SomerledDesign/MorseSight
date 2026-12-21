//! Local operator profiles: per person practice time, streaks, lesson progress.
//!
//! Files live in `<app_data_dir>/profiles/`:
//!   profiles.json        index: active slug and profile order
//!   <slug>.json          one file per operator

use crate::testing::TestResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const KOCH_LESSONS: u32 = 43;
pub const DEFAULT_DAILY_GOAL_SECONDS: u32 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rank {
    pub name: &'static str,
    pub first_lesson: u32,
    pub last_lesson: u32,
}

pub const RANKS: [Rank; 6] = [
    Rank { name: "Signal Apprentice", first_lesson: 1, last_lesson: 7 },
    Rank { name: "Rhythm Copyist", first_lesson: 8, last_lesson: 15 },
    Rank { name: "Band Listener", first_lesson: 16, last_lesson: 23 },
    Rank { name: "Head Copyist", first_lesson: 24, last_lesson: 31 },
    Rank { name: "Speed Operator", first_lesson: 32, last_lesson: 39 },
    Rank { name: "20 WPM Master", first_lesson: 40, last_lesson: 43 },
];

/// Rank for the lesson an operator is working on (1 to 43).
pub fn rank_for_lesson(lesson: u32) -> Rank {
    let lesson = lesson.clamp(1, KOCH_LESSONS);
    RANKS
        .iter()
        .copied()
        .find(|rank| lesson >= rank.first_lesson && lesson <= rank.last_lesson)
        .unwrap_or(RANKS[RANKS.len() - 1])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    #[default]
    None,
    KeepDrilling,
    GettingClose,
    ReadyForTest,
}

impl Confidence {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
            "none" => Some(Self::None),
            "keep_drilling" => Some(Self::KeepDrilling),
            "getting_close" => Some(Self::GettingClose),
            "ready_for_test" => Some(Self::ReadyForTest),
            _ => None,
        }
    }

    fn xp(self) -> u32 {
        match self {
            Self::None => 0,
            Self::KeepDrilling => 5,
            Self::GettingClose => 10,
            Self::ReadyForTest => 20,
        }
    }

    /// Self rating says the lesson felt good enough to move on.
    fn advances(self) -> bool {
        matches!(self, Self::ReadyForTest)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct LessonProgress {
    pub practice_runs: u32,
    pub practice_seconds: u32,
    pub confidence: Confidence,
    pub passed: bool,
    pub best_score: Option<f32>,
    pub xp: u32,
    #[serde(default)]
    pub tests_taken: u32,
    #[serde(default)]
    pub tests_passed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TestSummary {
    pub lesson: u32,
    pub date: String,
    pub weighted_score_pct: f32,
    pub raw_accuracy_pct: f32,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub slug: String,
    pub name: String,
    pub created: String,
    pub daily_goal_seconds: u32,
    pub daily_seconds: BTreeMap<String, u32>,
    pub best_streak_days: u32,
    pub free_play: bool,
    pub xp: u32,
    pub lessons: BTreeMap<u32, LessonProgress>,
    /// Pass 2: keyboard warm up finished or skipped.
    #[serde(default)]
    pub keyboard_warmup_done: bool,
    /// Pass 2: missed prompts per heard character.
    #[serde(default)]
    pub char_misses: BTreeMap<String, u32>,
    /// Pass 2: "HEARD>TYPED" confusion counts.
    #[serde(default)]
    pub confusions: BTreeMap<String, u32>,
    /// Pass 2: recent test summaries, newest last.
    #[serde(default)]
    pub test_history: Vec<TestSummary>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            slug: String::new(),
            name: String::new(),
            created: String::new(),
            daily_goal_seconds: DEFAULT_DAILY_GOAL_SECONDS,
            daily_seconds: BTreeMap::new(),
            best_streak_days: 0,
            free_play: false,
            xp: 0,
            lessons: BTreeMap::new(),
            keyboard_warmup_done: false,
            char_misses: BTreeMap::new(),
            confusions: BTreeMap::new(),
            test_history: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonView {
    pub lesson: u32,
    pub practice_runs: u32,
    pub practice_seconds: u32,
    pub confidence: Confidence,
    pub passed: bool,
    pub best_score: Option<f32>,
    pub xp: u32,
    pub unlocked: bool,
    pub tests_taken: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    pub slug: String,
    pub name: String,
    pub today: String,
    pub today_seconds: u32,
    pub daily_goal_seconds: u32,
    pub goal_met_today: bool,
    pub current_streak_days: u32,
    pub best_streak_days: u32,
    pub free_play: bool,
    pub xp: u32,
    pub current_lesson: u32,
    pub unlocked_through: u32,
    pub rank: String,
    pub rank_index: u32,
    pub lessons_ready: u32,
    pub lessons_passed: u32,
    pub lessons: Vec<LessonView>,
    pub keyboard_warmup_done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ProfileIndex {
    active: String,
    profiles: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub slug: String,
    pub name: String,
    pub active: bool,
}

// ---------- dates (proleptic Gregorian, no external crate) ----------

pub fn parse_date(date: &str) -> Option<i64> {
    let parts: Vec<&str> = date.trim().split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn valid_today(today: &str) -> Result<i64, String> {
    parse_date(today).ok_or_else(|| format!("Bad date '{today}', expected YYYY-MM-DD"))
}

// ---------- streak math ----------

impl Profile {
    fn goal(&self) -> u32 {
        self.daily_goal_seconds.max(1)
    }

    fn met_on(&self, day: i64, days: &BTreeMap<i64, u32>) -> bool {
        days.get(&day).copied().unwrap_or(0) >= self.goal()
    }

    fn day_map(&self) -> BTreeMap<i64, u32> {
        self.daily_seconds
            .iter()
            .filter_map(|(date, seconds)| parse_date(date).map(|day| (day, *seconds)))
            .collect()
    }

    /// Consecutive goal days ending today; if today is still in progress,
    /// the run ending yesterday is kept alive.
    pub fn current_streak(&self, today: i64) -> u32 {
        let days = self.day_map();
        let mut cursor = if self.met_on(today, &days) {
            today
        } else if self.met_on(today - 1, &days) {
            today - 1
        } else {
            return 0;
        };
        let mut streak = 0;
        while self.met_on(cursor, &days) {
            streak += 1;
            cursor -= 1;
        }
        streak
    }

    pub fn longest_streak(&self) -> u32 {
        let days = self.day_map();
        let mut best = 0;
        let mut run = 0;
        let mut previous: Option<i64> = None;
        for (&day, &seconds) in &days {
            if seconds < self.goal() {
                run = 0;
                previous = None;
                continue;
            }
            run = match previous {
                Some(prev) if prev + 1 == day => run + 1,
                _ => 1,
            };
            previous = Some(day);
            best = best.max(run);
        }
        best
    }

    fn lesson_done(&self, lesson: u32) -> bool {
        self.lessons
            .get(&lesson)
            .map(|progress| progress.passed || progress.confidence.advances())
            .unwrap_or(false)
    }

    /// Highest lesson the operator may open without Free Play.
    pub fn unlocked_through(&self) -> u32 {
        let mut lesson = 1;
        while lesson < KOCH_LESSONS && self.lesson_done(lesson) {
            lesson += 1;
        }
        lesson
    }

    /// First lesson not yet marked ready (or passed); 43 once all are done.
    pub fn current_lesson(&self) -> u32 {
        self.unlocked_through()
    }

    pub fn view(&self, today: &str) -> ProfileView {
        let today_day = parse_date(today);
        let today_seconds = self.daily_seconds.get(today).copied().unwrap_or(0);
        let current_streak_days = today_day.map(|day| self.current_streak(day)).unwrap_or(0);
        let best = self.best_streak_days.max(self.longest_streak()).max(current_streak_days);
        let unlocked_through = self.unlocked_through();
        let current_lesson = self.current_lesson();
        let rank = rank_for_lesson(current_lesson);
        let rank_index = RANKS.iter().position(|r| r.name == rank.name).unwrap_or(0) as u32 + 1;
        let lessons = (1..=KOCH_LESSONS)
            .map(|lesson| {
                let progress = self.lessons.get(&lesson).cloned().unwrap_or_default();
                LessonView {
                    lesson,
                    practice_runs: progress.practice_runs,
                    practice_seconds: progress.practice_seconds,
                    confidence: progress.confidence,
                    passed: progress.passed,
                    best_score: progress.best_score,
                    xp: progress.xp,
                    unlocked: self.free_play || lesson <= unlocked_through,
                    tests_taken: progress.tests_taken,
                }
            })
            .collect();
        ProfileView {
            slug: self.slug.clone(),
            name: self.name.clone(),
            today: today.to_string(),
            today_seconds,
            daily_goal_seconds: self.goal(),
            goal_met_today: today_seconds >= self.goal(),
            current_streak_days,
            best_streak_days: best,
            free_play: self.free_play,
            xp: self.xp,
            current_lesson,
            unlocked_through,
            rank: rank.name.to_string(),
            rank_index,
            lessons_ready: (1..=KOCH_LESSONS)
                .filter(|lesson| {
                    self.lessons
                        .get(lesson)
                        .map(|p| p.confidence == Confidence::ReadyForTest)
                        .unwrap_or(false)
                })
                .count() as u32,
            keyboard_warmup_done: self.keyboard_warmup_done,
            lessons_passed: (1..=KOCH_LESSONS)
                .filter(|lesson| self.lessons.get(lesson).map(|p| p.passed).unwrap_or(false))
                .count() as u32,
            lessons,
        }
    }

    /// Add active practice seconds for `today`, optionally on a Koch lesson.
    pub fn add_practice(&mut self, today: &str, seconds: u32, lesson: Option<u32>, run_completed: bool) -> Result<(), String> {
        valid_today(today)?;
        let seconds = seconds.min(6 * 3600);
        if seconds > 0 {
            *self.daily_seconds.entry(today.to_string()).or_insert(0) += seconds;
        }
        if let Some(lesson) = lesson.filter(|l| (1..=KOCH_LESSONS).contains(l)) {
            let progress = self.lessons.entry(lesson).or_default();
            progress.practice_seconds += seconds;
            if run_completed {
                progress.practice_runs += 1;
                progress.xp += 2;
                self.xp += 2;
            }
        }
        self.best_streak_days = self.best_streak_days.max(self.longest_streak());
        Ok(())
    }

    /// Honor system check in after listen only practice.
    pub fn check_in(&mut self, lesson: u32, confidence: Confidence) -> Result<(), String> {
        if !(1..=KOCH_LESSONS).contains(&lesson) {
            return Err(format!("Lesson {lesson} is outside 1 to {KOCH_LESSONS}"));
        }
        if confidence == Confidence::None {
            return Err("Pick a rating".into());
        }
        let progress = self.lessons.entry(lesson).or_default();
        progress.confidence = confidence;
        let gained = confidence.xp();
        progress.xp += gained;
        self.xp += gained;
        Ok(())
    }
}

impl Profile {
    /// Apply a scored Keyboard Test to this operator.
    pub fn record_test(&mut self, today: &str, lesson: u32, result: &TestResult) -> Result<(), String> {
        valid_today(today)?;
        if !(1..=KOCH_LESSONS).contains(&lesson) {
            return Err(format!("Lesson {lesson} is outside 1 to {KOCH_LESSONS}"));
        }
        {
            let progress = self.lessons.entry(lesson).or_default();
            progress.tests_taken += 1;
            if result.passed {
                progress.tests_passed += 1;
                progress.passed = true;
            }
            let score = result.weighted_score_pct;
            progress.best_score = Some(progress.best_score.map_or(score, |best| best.max(score)));
            progress.xp += result.xp_awarded;
        }
        self.xp += result.xp_awarded;
        for stat in &result.per_char {
            if stat.misses > 0 {
                *self.char_misses.entry(stat.symbol.clone()).or_insert(0) += stat.misses;
            }
        }
        for confusion in &result.confusions {
            let key = format!("{}>{}", confusion.expected, confusion.answered);
            *self.confusions.entry(key).or_insert(0) += confusion.count;
        }
        self.test_history.push(TestSummary {
            lesson,
            date: today.to_string(),
            weighted_score_pct: result.weighted_score_pct,
            raw_accuracy_pct: result.raw_accuracy_pct,
            passed: result.passed,
        });
        if self.test_history.len() > 200 {
            let drop = self.test_history.len() - 200;
            self.test_history.drain(..drop);
        }
        Ok(())
    }
}

// ---------- storage ----------

pub fn profiles_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("profiles")
}

fn index_path(data_dir: &Path) -> PathBuf {
    profiles_dir(data_dir).join("profiles.json")
}

fn profile_path(data_dir: &Path, slug: &str) -> PathBuf {
    profiles_dir(data_dir).join(format!("{slug}.json"))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let raw = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, raw).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !slug.is_empty() && !dash {
            slug.push('-');
            dash = true;
        }
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() || slug == "profiles" {
        "operator".into()
    } else {
        slug
    }
}

fn clean_name(name: &str) -> Result<String, String> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Operator name cannot be empty".into());
    }
    Ok(name.chars().take(32).collect())
}

fn read_index(data_dir: &Path) -> ProfileIndex {
    fs::read_to_string(index_path(data_dir))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_index(data_dir: &Path, index: &ProfileIndex) -> Result<(), String> {
    write_json(&index_path(data_dir), index)
}

fn load_profile(data_dir: &Path, slug: &str) -> Option<Profile> {
    let raw = fs::read_to_string(profile_path(data_dir, slug)).ok()?;
    let mut profile: Profile = serde_json::from_str(&raw).ok()?;
    profile.slug = slug.to_string();
    if profile.name.trim().is_empty() {
        profile.name = slug.to_string();
    }
    if profile.daily_goal_seconds == 0 {
        profile.daily_goal_seconds = DEFAULT_DAILY_GOAL_SECONDS;
    }
    Some(profile)
}

fn save_profile(data_dir: &Path, profile: &Profile) -> Result<(), String> {
    write_json(&profile_path(data_dir, &profile.slug), profile)
}

/// Make sure there is at least one profile and the active slug points at one.
fn ensure_index(data_dir: &Path, today: &str) -> Result<ProfileIndex, String> {
    fs::create_dir_all(profiles_dir(data_dir)).map_err(|e| e.to_string())?;
    let mut index = read_index(data_dir);
    index.profiles.retain(|slug| profile_path(data_dir, slug).is_file());
    // Pick up profile files that exist but are missing from the index.
    if let Ok(entries) = fs::read_dir(profiles_dir(data_dir)) {
        let mut found: Vec<String> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let stem = name.strip_suffix(".json")?.to_string();
                (stem != "profiles").then_some(stem)
            })
            .collect();
        found.sort();
        for slug in found {
            if !index.profiles.contains(&slug) {
                index.profiles.push(slug);
            }
        }
    }
    if index.profiles.is_empty() {
        let profile = Profile {
            slug: "operator-1".into(),
            name: "Operator 1".into(),
            created: today.to_string(),
            ..Profile::default()
        };
        save_profile(data_dir, &profile)?;
        index.profiles.push(profile.slug);
    }
    if !index.profiles.contains(&index.active) {
        index.active = index.profiles[0].clone();
    }
    save_index(data_dir, &index)?;
    Ok(index)
}

fn active_profile(data_dir: &Path, today: &str) -> Result<Profile, String> {
    let index = ensure_index(data_dir, today)?;
    load_profile(data_dir, &index.active).ok_or_else(|| "Active profile could not be read".to_string())
}

pub fn list_profiles(data_dir: &Path, today: &str) -> Result<Vec<ProfileSummary>, String> {
    let index = ensure_index(data_dir, today)?;
    Ok(index
        .profiles
        .iter()
        .map(|slug| ProfileSummary {
            slug: slug.clone(),
            name: load_profile(data_dir, slug)
                .map(|p| p.name)
                .unwrap_or_else(|| slug.clone()),
            active: *slug == index.active,
        })
        .collect())
}

pub fn get_active(data_dir: &Path, today: &str) -> Result<ProfileView, String> {
    Ok(active_profile(data_dir, today)?.view(today))
}

pub fn create_profile(data_dir: &Path, name: &str, today: &str) -> Result<ProfileView, String> {
    let name = clean_name(name)?;
    let mut index = ensure_index(data_dir, today)?;
    if index
        .profiles
        .iter()
        .any(|slug| load_profile(data_dir, slug).map(|p| p.name.eq_ignore_ascii_case(&name)).unwrap_or(false))
    {
        return Err(format!("An operator named {name} already exists"));
    }
    let base = slugify(&name);
    let mut slug = base.clone();
    let mut n = 2;
    while index.profiles.contains(&slug) || profile_path(data_dir, &slug).exists() {
        slug = format!("{base}-{n}");
        n += 1;
    }
    let profile = Profile {
        slug: slug.clone(),
        name,
        created: today.to_string(),
        ..Profile::default()
    };
    save_profile(data_dir, &profile)?;
    index.profiles.push(slug.clone());
    index.active = slug;
    save_index(data_dir, &index)?;
    Ok(profile.view(today))
}

pub fn switch_profile(data_dir: &Path, slug: &str, today: &str) -> Result<ProfileView, String> {
    let mut index = ensure_index(data_dir, today)?;
    if !index.profiles.iter().any(|s| s == slug) {
        return Err(format!("No operator '{slug}'"));
    }
    index.active = slug.to_string();
    save_index(data_dir, &index)?;
    get_active(data_dir, today)
}

pub fn rename_profile(data_dir: &Path, slug: &str, name: &str, today: &str) -> Result<ProfileView, String> {
    let name = clean_name(name)?;
    let index = ensure_index(data_dir, today)?;
    let mut profile = load_profile(data_dir, slug).ok_or_else(|| format!("No operator '{slug}'"))?;
    let clash = index.profiles.iter().any(|other| {
        other != slug
            && load_profile(data_dir, other)
                .map(|p| p.name.eq_ignore_ascii_case(&name))
                .unwrap_or(false)
    });
    if clash {
        return Err(format!("An operator named {name} already exists"));
    }
    profile.name = name;
    save_profile(data_dir, &profile)?;
    get_active(data_dir, today)
}

/// Delete an operator and its file. The last remaining operator cannot be deleted.
pub fn delete_profile(data_dir: &Path, slug: &str, today: &str) -> Result<ProfileView, String> {
    let mut index = ensure_index(data_dir, today)?;
    if !index.profiles.iter().any(|s| s == slug) {
        return Err(format!("No operator '{slug}'"));
    }
    if index.profiles.len() <= 1 {
        return Err("Keep at least one operator".into());
    }
    index.profiles.retain(|s| s != slug);
    let path = profile_path(data_dir, slug);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    if index.active == slug {
        index.active = index.profiles[0].clone();
    }
    save_index(data_dir, &index)?;
    get_active(data_dir, today)
}

fn update_active<F: FnOnce(&mut Profile) -> Result<(), String>>(
    data_dir: &Path,
    today: &str,
    update: F,
) -> Result<ProfileView, String> {
    let mut profile = active_profile(data_dir, today)?;
    update(&mut profile)?;
    save_profile(data_dir, &profile)?;
    Ok(profile.view(today))
}

pub fn record_practice(
    data_dir: &Path,
    today: &str,
    seconds: u32,
    lesson: Option<u32>,
    run_completed: bool,
) -> Result<ProfileView, String> {
    update_active(data_dir, today, |profile| {
        profile.add_practice(today, seconds, lesson, run_completed)
    })
}

pub fn record_check_in(
    data_dir: &Path,
    today: &str,
    lesson: u32,
    confidence: &str,
) -> Result<ProfileView, String> {
    let confidence = Confidence::parse(confidence).ok_or_else(|| format!("Unknown rating '{confidence}'"))?;
    update_active(data_dir, today, |profile| profile.check_in(lesson, confidence))
}

pub fn set_free_play(data_dir: &Path, today: &str, enabled: bool) -> Result<ProfileView, String> {
    update_active(data_dir, today, |profile| {
        profile.free_play = enabled;
        Ok(())
    })
}

pub fn record_test_result(
    data_dir: &Path,
    today: &str,
    lesson: u32,
    result: &TestResult,
) -> Result<ProfileView, String> {
    update_active(data_dir, today, |profile| profile.record_test(today, lesson, result))
}

pub fn mark_warmup_done(data_dir: &Path, today: &str) -> Result<ProfileView, String> {
    update_active(data_dir, today, |profile| {
        profile.keyboard_warmup_done = true;
        Ok(())
    })
}

/// Characters this operator misses most, for weighting future tests.
pub fn active_weak_chars(data_dir: &Path, today: &str) -> Result<BTreeMap<String, u32>, String> {
    Ok(active_profile(data_dir, today)?.char_misses)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str) -> i64 {
        parse_date(date).unwrap()
    }

    #[test]
    fn date_math_handles_month_and_leap_boundaries() {
        assert_eq!(day("2026-03-01") - day("2026-02-28"), 1);
        assert_eq!(day("2024-03-01") - day("2024-02-28"), 2);
        assert_eq!(day("2027-01-01") - day("2026-12-31"), 1);
        assert!(parse_date("2026-02-30").is_none());
        assert!(parse_date("2026-1-01").is_none());
    }

    #[test]
    fn creates_default_operator_and_lists_it() {
        let dir = tempfile::tempdir().unwrap();
        let list = list_profiles(dir.path(), "2026-12-20").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Operator 1");
        assert!(list[0].active);
        assert!(profiles_dir(dir.path()).join("operator-1.json").is_file());
        assert!(profiles_dir(dir.path()).join("profiles.json").is_file());
        let view = get_active(dir.path(), "2026-12-20").unwrap();
        assert_eq!(view.daily_goal_seconds, 600);
        assert_eq!(view.current_lesson, 1);
        assert_eq!(view.rank, "Signal Apprentice");
        assert!(view.lessons[0].unlocked);
        assert!(!view.lessons[1].unlocked);
    }

    #[test]
    fn creates_switches_renames_and_deletes_operators() {
        let dir = tempfile::tempdir().unwrap();
        let kevin = create_profile(dir.path(), "Kevin", "2026-12-20").unwrap();
        assert_eq!(kevin.slug, "kevin");
        assert_eq!(kevin.name, "Kevin");
        create_profile(dir.path(), "Guest", "2026-12-20").unwrap();
        assert!(create_profile(dir.path(), "kevin", "2026-12-20").is_err());
        let list = list_profiles(dir.path(), "2026-12-20").unwrap();
        assert_eq!(list.len(), 3);
        assert!(list.iter().any(|p| p.slug == "guest" && p.active));

        let switched = switch_profile(dir.path(), "kevin", "2026-12-20").unwrap();
        assert_eq!(switched.name, "Kevin");
        // Progress stays with each operator.
        record_practice(dir.path(), "2026-12-20", 120, Some(1), true).unwrap();
        switch_profile(dir.path(), "guest", "2026-12-20").unwrap();
        assert_eq!(get_active(dir.path(), "2026-12-20").unwrap().today_seconds, 0);
        switch_profile(dir.path(), "kevin", "2026-12-20").unwrap();
        assert_eq!(get_active(dir.path(), "2026-12-20").unwrap().today_seconds, 120);

        rename_profile(dir.path(), "kevin", "Kevin M", "2026-12-20").unwrap();
        assert_eq!(get_active(dir.path(), "2026-12-20").unwrap().name, "Kevin M");
        assert!(switch_profile(dir.path(), "nobody", "2026-12-20").is_err());

        delete_profile(dir.path(), "kevin", "2026-12-20").unwrap();
        assert!(!profiles_dir(dir.path()).join("kevin.json").exists());
        let list = list_profiles(dir.path(), "2026-12-20").unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list.iter().filter(|p| p.active).count(), 1);
        delete_profile(dir.path(), "guest", "2026-12-20").unwrap();
        assert!(delete_profile(dir.path(), "operator-1", "2026-12-20").is_err());
    }

    #[test]
    fn same_day_practice_accumulates_without_streak_until_goal() {
        let mut profile = Profile::default();
        profile.add_practice("2026-12-20", 200, None, false).unwrap();
        profile.add_practice("2026-12-20", 150, None, false).unwrap();
        let view = profile.view("2026-12-20");
        assert_eq!(view.today_seconds, 350);
        assert!(!view.goal_met_today);
        assert_eq!(view.current_streak_days, 0);
    }

    #[test]
    fn streak_increments_once_today_reaches_goal() {
        let mut profile = Profile::default();
        for date in ["2026-12-17", "2026-12-18", "2026-12-19"] {
            profile.add_practice(date, 600, None, false).unwrap();
        }
        // Today in progress: yesterday's run is kept.
        profile.add_practice("2026-12-20", 300, None, false).unwrap();
        assert_eq!(profile.view("2026-12-20").current_streak_days, 3);
        // Goal reached mid day: streak grows right away.
        profile.add_practice("2026-12-20", 300, None, false).unwrap();
        let view = profile.view("2026-12-20");
        assert!(view.goal_met_today);
        assert_eq!(view.current_streak_days, 4);
        assert_eq!(view.best_streak_days, 4);
    }

    #[test]
    fn missed_day_resets_streak_but_keeps_best() {
        let mut profile = Profile::default();
        for date in ["2026-12-10", "2026-12-11", "2026-12-12"] {
            profile.add_practice(date, 700, None, false).unwrap();
        }
        profile.add_practice("2026-12-13", 100, None, false).unwrap();
        // 14th missed entirely; on the 15th the streak is gone.
        let view = profile.view("2026-12-15");
        assert_eq!(view.current_streak_days, 0);
        assert_eq!(view.best_streak_days, 3);
        profile.add_practice("2026-12-15", 600, None, false).unwrap();
        let view = profile.view("2026-12-15");
        assert_eq!(view.current_streak_days, 1);
        assert_eq!(view.best_streak_days, 3);
    }

    #[test]
    fn streak_survives_across_month_boundary() {
        let mut profile = Profile::default();
        profile.add_practice("2026-12-31", 600, None, false).unwrap();
        profile.add_practice("2027-01-01", 600, None, false).unwrap();
        assert_eq!(profile.view("2027-01-01").current_streak_days, 2);
        assert_eq!(profile.view("2027-01-02").current_streak_days, 2);
        assert_eq!(profile.view("2027-01-03").current_streak_days, 0);
    }

    #[test]
    fn ranks_follow_lesson_tiers() {
        assert_eq!(rank_for_lesson(1).name, "Signal Apprentice");
        assert_eq!(rank_for_lesson(7).name, "Signal Apprentice");
        assert_eq!(rank_for_lesson(8).name, "Rhythm Copyist");
        assert_eq!(rank_for_lesson(16).name, "Band Listener");
        assert_eq!(rank_for_lesson(24).name, "Head Copyist");
        assert_eq!(rank_for_lesson(32).name, "Speed Operator");
        assert_eq!(rank_for_lesson(40).name, "20 WPM Master");
        assert_eq!(rank_for_lesson(43).name, "20 WPM Master");
    }

    #[test]
    fn check_in_persists_and_ready_unlocks_next_lesson() {
        let dir = tempfile::tempdir().unwrap();
        record_practice(dir.path(), "2026-12-20", 40, Some(1), true).unwrap();
        let view = record_check_in(dir.path(), "2026-12-20", 1, "getting_close").unwrap();
        assert_eq!(view.lessons[0].confidence, Confidence::GettingClose);
        assert_eq!(view.lessons[0].practice_runs, 1);
        assert_eq!(view.current_lesson, 1);
        assert!(!view.lessons[1].unlocked);

        let view = record_check_in(dir.path(), "2026-12-20", 1, "ready_for_test").unwrap();
        assert_eq!(view.lessons[0].confidence, Confidence::ReadyForTest);
        assert!(!view.lessons[0].passed, "ready is not the same as test passed");
        assert_eq!(view.current_lesson, 2);
        assert!(view.lessons[1].unlocked);
        assert!(!view.lessons[2].unlocked);
        assert_eq!(view.xp, 2 + 10 + 20);

        // Reload from disk.
        let reloaded = get_active(dir.path(), "2026-12-20").unwrap();
        assert_eq!(reloaded.lessons[0].confidence, Confidence::ReadyForTest);
        assert_eq!(reloaded.lessons[0].practice_seconds, 40);

        // Later downgrade pulls nothing back that was passed, but rating changes.
        let view = record_check_in(dir.path(), "2026-12-20", 1, "keep drilling").unwrap();
        assert_eq!(view.lessons[0].confidence, Confidence::KeepDrilling);
        assert_eq!(view.current_lesson, 1);
    }

    #[test]
    fn free_play_unlocks_every_lesson() {
        let dir = tempfile::tempdir().unwrap();
        let view = set_free_play(dir.path(), "2026-12-20", true).unwrap();
        assert!(view.free_play);
        assert!(view.lessons.iter().all(|lesson| lesson.unlocked));
        let view = set_free_play(dir.path(), "2026-12-20", false).unwrap();
        assert!(!view.lessons[5].unlocked);
    }

    #[test]
    fn rank_advances_with_frontier_lesson() {
        let mut profile = Profile::default();
        for lesson in 1..=7 {
            profile.check_in(lesson, Confidence::ReadyForTest).unwrap();
        }
        let view = profile.view("2026-12-20");
        assert_eq!(view.current_lesson, 8);
        assert_eq!(view.rank, "Rhythm Copyist");
        assert_eq!(view.rank_index, 2);
        assert_eq!(view.lessons_ready, 7);
    }

    #[test]
    fn rejects_bad_input() {
        let mut profile = Profile::default();
        assert!(profile.add_practice("12/20/2026", 10, None, false).is_err());
        assert!(profile.check_in(44, Confidence::ReadyForTest).is_err());
        assert!(profile.check_in(1, Confidence::None).is_err());
        assert!(Confidence::parse("ready-for-test") == Some(Confidence::ReadyForTest));
    }
}

#[cfg(test)]
mod pass_two_tests {
    use super::*;
    use crate::testing::{score_test, TestItem};

    fn items(correct: usize, wrong: usize) -> Vec<TestItem> {
        let mut out: Vec<TestItem> = (0..correct)
            .map(|_| TestItem { expected: "K".into(), answer: Some("K".into()), latency_ms: 600 })
            .collect();
        out.extend((0..wrong).map(|_| TestItem {
            expected: "K".into(),
            answer: Some("R".into()),
            latency_ms: 600,
        }));
        out
    }

    #[test]
    fn loads_pass_one_profile_without_pass_two_fields() {
        let dir = tempfile::tempdir().unwrap();
        let profiles = profiles_dir(dir.path());
        fs::create_dir_all(&profiles).unwrap();
        fs::write(
            profiles.join("operator-1.json"),
            r#"{
  "slug": "operator-1",
  "name": "W8VOS",
  "created": "2026-12-20",
  "dailyGoalSeconds": 600,
  "dailySeconds": { "2026-12-20": 275 },
  "bestStreakDays": 0,
  "freePlay": false,
  "xp": 29,
  "lessons": {
    "1": {
      "practiceRuns": 2,
      "practiceSeconds": 255,
      "confidence": "ready_for_test",
      "passed": false,
      "bestScore": null,
      "xp": 29
    }
  }
}"#,
        )
        .unwrap();
        fs::write(profiles.join("profiles.json"), r#"{"active":"operator-1","profiles":["operator-1"]}"#).unwrap();
        let view = get_active(dir.path(), "2026-12-20").unwrap();
        assert_eq!(view.name, "W8VOS");
        assert_eq!(view.xp, 29);
        assert_eq!(view.today_seconds, 275);
        assert_eq!(view.lessons[0].confidence, Confidence::ReadyForTest);
        assert_eq!(view.lessons[0].practice_runs, 2);
        assert_eq!(view.current_lesson, 2, "Pass 1 ready rating still unlocks lesson 2");
        assert!(!view.keyboard_warmup_done);
        assert_eq!(view.lessons[0].tests_taken, 0);
    }

    #[test]
    fn passing_test_marks_passed_best_score_xp_and_confusions() {
        let dir = tempfile::tempdir().unwrap();
        let pass = score_test(&items(24, 1));
        assert!(pass.passed);
        let view = record_test_result(dir.path(), "2026-12-20", 1, &pass).unwrap();
        assert!(view.lessons[0].passed);
        assert_eq!(view.lessons[0].best_score, Some(96.0));
        assert_eq!(view.lessons[0].tests_taken, 1);
        assert_eq!(view.xp, 40);
        assert_eq!(view.current_lesson, 2);
        assert!(view.lessons[1].unlocked);

        let fail = score_test(&items(15, 10));
        assert!(!fail.passed);
        let view = record_test_result(dir.path(), "2026-12-20", 2, &fail).unwrap();
        assert!(!view.lessons[1].passed);
        assert_eq!(view.lessons[1].best_score, Some(60.0));
        assert_eq!(view.xp, 55);
        assert_eq!(view.current_lesson, 2, "failed test does not unlock lesson 3");

        let stored = load_profile(dir.path(), "operator-1").unwrap();
        assert_eq!(stored.char_misses.get("K"), Some(&11));
        assert_eq!(stored.confusions.get("K>R"), Some(&11));
        assert_eq!(stored.test_history.len(), 2);

        // A lower later score does not reduce the best score.
        let lower = score_test(&items(23, 2));
        let view = record_test_result(dir.path(), "2026-12-20", 1, &lower).unwrap();
        assert_eq!(view.lessons[0].best_score, Some(96.0));
        assert!(view.lessons[0].passed);
    }

    #[test]
    fn warmup_flag_persists() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!get_active(dir.path(), "2026-12-20").unwrap().keyboard_warmup_done);
        mark_warmup_done(dir.path(), "2026-12-20").unwrap();
        assert!(get_active(dir.path(), "2026-12-20").unwrap().keyboard_warmup_done);
    }
}
