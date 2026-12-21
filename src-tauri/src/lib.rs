mod filename;
mod generator;
mod lesson;
mod media;
mod profiles;
mod settings;
mod spoken;
mod testing;
mod tokenizer;
mod tutorials;

use filename::{canonical_symbol, BASE_SYMBOLS};
use generator::generate_groups;
use lesson::{parse_lesson, LessonParse};
use media::{find_bundled_media, resolve_clip, scan_media_root_with_source, MediaScan, ResolvedClip};
use rand::rngs::StdRng;
use rand::SeedableRng;
use settings::{load_settings, save_settings, Settings};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use profiles::ProfileView;
use tokenizer::{tokenize, TokenizeResult};
use tutorials::{bundled_tutorials_dir, list_tutorials, TutorialInfo};

struct AppState {
    settings: Mutex<Settings>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    settings: Settings,
    scan: MediaScan,
    base_symbols: Vec<String>,
    tutorials: Vec<TutorialInfo>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LoadedTutorial {
    info: TutorialInfo,
    text: String,
    parse: LessonParse,
}

#[tauri::command]
fn bootstrap(app: AppHandle, state: State<AppState>) -> Result<Bootstrap, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let scan = current_scan(&app, &settings)?;
    let tutorials = current_tutorials(&app, &settings)?;
    Ok(Bootstrap {
        settings,
        scan,
        base_symbols: BASE_SYMBOLS.iter().map(|s| (*s).to_string()).collect(),
        tutorials,
    })
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<Settings, String> {
    Ok(state.settings.lock().map_err(|e| e.to_string())?.clone())
}

#[tauri::command]
fn save_operator_settings(
    app: AppHandle,
    state: State<AppState>,
    mut settings: Settings,
) -> Result<Settings, String> {
    settings.sanitize();
    persist(&app, &settings)?;
    *state.settings.lock().map_err(|e| e.to_string())? = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn set_media_root(
    app: AppHandle,
    state: State<AppState>,
    path: String,
) -> Result<MediaScan, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("Media root is not a folder: {path}"));
    }
    allow_media_path(&app, &root)?;

    let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
    settings.media_root = Some(path);
    settings.sanitize();
    persist(&app, &settings)?;
    current_scan(&app, &settings)
}

#[tauri::command]
fn clear_media_root(app: AppHandle, state: State<AppState>) -> Result<MediaScan, String> {
    let mut settings = state.settings.lock().map_err(|e| e.to_string())?;
    settings.media_root = None;
    persist(&app, &settings)?;
    current_scan(&app, &settings)
}

#[tauri::command]
fn scan_media(app: AppHandle, state: State<AppState>) -> Result<MediaScan, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    current_scan(&app, &settings)
}

#[tauri::command]
fn resolve_clip_path(
    app: AppHandle,
    state: State<AppState>,
    symbol: String,
    speed: String,
    flash: bool,
) -> Result<ResolvedClip, String> {
    let canonical = canonical_symbol(&symbol).ok_or_else(|| format!("Unknown symbol '{symbol}'"))?;
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    let (root, _, _) = media_root_for(&app, &settings)?;
    resolve_clip(&root, &speed, &canonical, flash)
}

#[tauri::command]
fn tokenize_text(text: String) -> TokenizeResult {
    tokenize(&text)
}

#[tauri::command]
fn parse_lesson_text(text: String) -> LessonParse {
    parse_lesson(&text)
}

#[tauri::command]
fn list_training_files(app: AppHandle, state: State<AppState>) -> Result<Vec<TutorialInfo>, String> {
    let settings = state.settings.lock().map_err(|e| e.to_string())?.clone();
    current_tutorials(&app, &settings)
}

#[tauri::command]
fn load_tutorial(path: String) -> Result<LoadedTutorial, String> {
    let file = PathBuf::from(&path);
    if !file.is_file() {
        return Err(format!("Tutorial not found: {path}"));
    }
    let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let parse = parse_lesson(&text);
    let file_name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let lesson = file_name
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok();
    Ok(LoadedTutorial {
        info: TutorialInfo {
            id: path.clone(),
            path,
            lesson,
            title: parse
                .title
                .clone()
                .unwrap_or_else(|| file_name.clone()),
            chars: parse.chars.clone(),
            source: "file".into(),
        },
        text,
        parse,
    })
}

#[tauri::command]
fn generate_group(
    active: Vec<String>,
    trouble: Vec<String>,
    group_count: u32,
    group_size: u32,
) -> Result<String, String> {
    let mut rng = StdRng::from_entropy();
    generate_groups(
        &active,
        &trouble,
        group_count as usize,
        group_size as usize,
        &mut rng,
    )
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    let file = PathBuf::from(&path);
    if !file.is_file() {
        return Err(format!("Not a file: {path}"));
    }
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "txt" && ext != "text" {
        return Err("Only .txt practice files can be loaded.".into());
    }
    fs::read_to_string(&file).map_err(|e| e.to_string())
}

fn persist(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| e.to_string())?;
    save_settings(&dir, settings)
}

fn current_scan(app: &AppHandle, settings: &Settings) -> Result<MediaScan, String> {
    let (root, using_demo, using_bundled) = media_root_for(app, settings)?;
    allow_media_path(app, &root)?;
    Ok(scan_media_root_with_source(&root, using_demo, using_bundled))
}

fn media_root_for(app: &AppHandle, settings: &Settings) -> Result<(PathBuf, bool, bool), String> {
    if let Some(root) = settings.media_root.as_ref() {
        let path = PathBuf::from(root);
        if path.is_dir() {
            return Ok((path, false, false));
        }
    }
    if let Some(bundled) = bundled_media_dir(app) {
        return Ok((bundled, false, true));
    }
    Ok((demo_media_dir(app)?, true, false))
}

fn bundled_media_dir(app: &AppHandle) -> Option<PathBuf> {
    find_bundled_media(
        app.path().resource_dir().ok(),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    )
}

fn current_tutorials(app: &AppHandle, settings: &Settings) -> Result<Vec<TutorialInfo>, String> {
    let bundled = bundled_tutorials_dir(
        app.path().resource_dir().ok(),
        Path::new(env!("CARGO_MANIFEST_DIR")),
    );
    let media_root = media_root_for(app, settings)
        .ok()
        .map(|(root, _, _)| root)
        .filter(|path| path.is_dir());
    Ok(list_tutorials(&bundled, media_root.as_deref()))
}

fn demo_media_dir(app: &AppHandle) -> Result<PathBuf, String> {
    if let Ok(resource_dir) = app.path().resource_dir() {
        let bundled = resource_dir.join("demo-media");
        if bundled.is_dir() {
            return Ok(bundled);
        }
        let nested = resource_dir.join("resources").join("demo-media");
        if nested.is_dir() {
            return Ok(nested);
        }
    }

    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("demo-media");
    if manifest.is_dir() {
        return Ok(manifest);
    }

    Err("Demo media pack is missing.".into())
}

fn allow_media_path(app: &AppHandle, path: &Path) -> Result<(), String> {
    app.asset_protocol_scope()
        .allow_directory(path, true)
        .map_err(|e| e.to_string())
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}


fn profile_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_profiles(app: AppHandle, today: String) -> Result<Vec<profiles::ProfileSummary>, String> {
    profiles::list_profiles(&profile_data_dir(&app)?, &today)
}

#[tauri::command]
fn get_active_profile(app: AppHandle, today: String) -> Result<ProfileView, String> {
    profiles::get_active(&profile_data_dir(&app)?, &today)
}

#[tauri::command]
fn create_profile(app: AppHandle, name: String, today: String) -> Result<ProfileView, String> {
    profiles::create_profile(&profile_data_dir(&app)?, &name, &today)
}

#[tauri::command]
fn switch_profile(app: AppHandle, slug: String, today: String) -> Result<ProfileView, String> {
    profiles::switch_profile(&profile_data_dir(&app)?, &slug, &today)
}

#[tauri::command]
fn rename_profile(app: AppHandle, slug: String, name: String, today: String) -> Result<ProfileView, String> {
    profiles::rename_profile(&profile_data_dir(&app)?, &slug, &name, &today)
}

#[tauri::command]
fn delete_profile(app: AppHandle, slug: String, today: String) -> Result<ProfileView, String> {
    profiles::delete_profile(&profile_data_dir(&app)?, &slug, &today)
}

#[tauri::command]
fn record_practice(
    app: AppHandle,
    today: String,
    seconds: u32,
    lesson: Option<u32>,
    run_completed: bool,
) -> Result<ProfileView, String> {
    profiles::record_practice(&profile_data_dir(&app)?, &today, seconds, lesson, run_completed)
}

#[tauri::command]
fn record_check_in(app: AppHandle, today: String, lesson: u32, confidence: String) -> Result<ProfileView, String> {
    profiles::record_check_in(&profile_data_dir(&app)?, &today, lesson, &confidence)
}

#[tauri::command]
fn set_free_play(app: AppHandle, today: String, enabled: bool) -> Result<ProfileView, String> {
    profiles::set_free_play(&profile_data_dir(&app)?, &today, enabled)
}


#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordedTest {
    result: testing::TestResult,
    profile: ProfileView,
}

#[tauri::command]
fn generate_test_sequence(
    app: AppHandle,
    today: String,
    chars: Vec<String>,
    new_chars: Vec<String>,
    length: usize,
    seed: u64,
) -> Result<Vec<String>, String> {
    let weak = profiles::active_weak_chars(&profile_data_dir(&app)?, &today)?;
    Ok(testing::generate_sequence(&chars, &new_chars, &weak, length.min(100), seed))
}

#[tauri::command]
fn score_keyboard_test(items: Vec<testing::TestItem>) -> testing::TestResult {
    testing::score_test(&items)
}

#[tauri::command]
fn record_test_result(
    app: AppHandle,
    today: String,
    lesson: u32,
    items: Vec<testing::TestItem>,
) -> Result<RecordedTest, String> {
    let result = testing::score_test(&items);
    let profile = profiles::record_test_result(&profile_data_dir(&app)?, &today, lesson, &result)?;
    Ok(RecordedTest { result, profile })
}

#[tauri::command]
fn mark_warmup_done(app: AppHandle, today: String) -> Result<ProfileView, String> {
    profiles::mark_warmup_done(&profile_data_dir(&app)?, &today)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = config_dir(app.handle()).map_err(std::io::Error::other)?;
            let settings = load_settings(&dir);
            if let Ok(resource_dir) = app.path().resource_dir() {
                let _ = allow_media_path(app.handle(), &resource_dir);
            }
            if let Ok((root, _, _)) = media_root_for(app.handle(), &settings) {
                let _ = allow_media_path(app.handle(), &root);
            }
            if let Some(bundled) = bundled_media_dir(app.handle()) {
                let _ = allow_media_path(app.handle(), &bundled);
            }
            if let Ok(demo) = demo_media_dir(app.handle()) {
                let _ = allow_media_path(app.handle(), &demo);
            }
            app.manage(AppState {
                settings: Mutex::new(settings),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            get_settings,
            save_operator_settings,
            set_media_root,
            clear_media_root,
            scan_media,
            resolve_clip_path,
            tokenize_text,
            parse_lesson_text,
            list_training_files,
            load_tutorial,
            generate_group,
            read_text_file,
            list_profiles,
            get_active_profile,
            create_profile,
            switch_profile,
            rename_profile,
            delete_profile,
            record_practice,
            record_check_in,
            set_free_play,
            generate_test_sequence,
            score_keyboard_test,
            record_test_result,
            mark_warmup_done
        ])
        .run(tauri::generate_context!())
        .expect("error while running MorseSight");
}
