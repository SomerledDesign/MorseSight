//! Discovers MorseSight speed packs and resolves clip paths.

use crate::filename::{all_cw_symbols, clip_filename, symbol_from_filename, BASE_SYMBOLS};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedPack {
    pub id: String,
    pub wpm: u32,
    pub path: String,
    pub flash_available: bool,
    pub cw_symbols: Vec<String>,
    pub flash_symbols: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaScan {
    pub media_root: String,
    pub using_demo: bool,
    pub using_bundled: bool,
    pub speeds: Vec<SpeedPack>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedClip {
    pub symbol: String,
    pub filename: String,
    pub path: String,
    pub exists: bool,
    pub flash_requested: bool,
    pub flash_used: bool,
    pub fallback: bool,
}

pub fn scan_media_root_with_source(root: &Path, using_demo: bool, using_bundled: bool) -> MediaScan {
    let mut speeds = discover_speeds(root);
    speeds.sort_by_key(|pack| pack.wpm);
    MediaScan {
        media_root: frontend_path(root),
        using_demo,
        using_bundled,
        speeds,
    }
}

/// Locate the bundled 20 WPM pack inside Tauri resources, with a dev fallback.
pub fn find_bundled_media(resource_dir: Option<PathBuf>, manifest_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(resource_dir) = resource_dir {
        candidates.push(resource_dir.join("media"));
        candidates.push(resource_dir.join("resources").join("media"));
    }
    candidates.push(manifest_dir.join("resources").join("media"));
    candidates
        .into_iter()
        .find(|path| path.join("20wpm").is_dir())
}

/// Path string safe for Tauri's asset protocol and `convertFileSrc`.
/// Windows `canonicalize()` prefixes paths with `\\?\`, which breaks asset URLs.
pub fn frontend_path(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    strip_verbatim_prefix(&resolved.to_string_lossy())
}

pub fn strip_verbatim_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        path.to_string()
    }
}

pub fn discover_speeds(root: &Path) -> Vec<SpeedPack> {
    let mut speeds = Vec::new();
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(wpm) = parse_speed_folder(&name) {
                speeds.push(scan_speed_pack(&path, &name, wpm));
            }
        }
    }

    if speeds.is_empty() && folder_has_clips(root) {
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "custom".into());
        let wpm = parse_speed_folder(&name).unwrap_or(20);
        speeds.push(scan_speed_pack(root, &name, wpm));
    }

    speeds
}

pub fn resolve_clip(
    root: &Path,
    speed_id: &str,
    symbol: &str,
    flash_requested: bool,
) -> Result<ResolvedClip, String> {
    let filename = clip_filename(symbol).ok_or_else(|| format!("Unknown symbol '{symbol}'"))?;
    let pack_dir = speed_pack_dir(root, speed_id);

    if flash_requested {
        let flash_path = pack_dir.join("flash").join(&filename);
        if flash_path.is_file() {
            return Ok(ResolvedClip {
                symbol: symbol.to_string(),
                filename,
                path: frontend_path(&flash_path),
                exists: true,
                flash_requested,
                flash_used: true,
                fallback: false,
            });
        }
    }

    let cw_path = pack_dir.join(&filename);
    let exists = cw_path.is_file();
    Ok(ResolvedClip {
        symbol: symbol.to_string(),
        filename,
        path: frontend_path(&cw_path),
        exists,
        flash_requested,
        flash_used: false,
        fallback: flash_requested && exists,
    })
}

fn speed_pack_dir(root: &Path, speed_id: &str) -> PathBuf {
    let nested = root.join(speed_id);
    if nested.is_dir() {
        nested
    } else {
        root.to_path_buf()
    }
}

fn scan_speed_pack(path: &Path, id: &str, wpm: u32) -> SpeedPack {
    let cw_symbols = list_symbols(path);
    let flash_dir = path.join("flash");
    let flash_available = flash_dir.is_dir();
    let flash_symbols = if flash_available {
        list_symbols(&flash_dir)
            .into_iter()
            .filter(|symbol| BASE_SYMBOLS.contains(&symbol.as_str()))
            .collect()
    } else {
        Vec::new()
    };

    SpeedPack {
        id: id.to_string(),
        wpm,
        path: frontend_path(path),
        flash_available,
        cw_symbols,
        flash_symbols,
    }
}

fn list_symbols(dir: &Path) -> Vec<String> {
    let mut symbols = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(symbol) = symbol_from_filename(&name) {
                if all_cw_symbols().contains(&symbol.as_str()) {
                    symbols.push(symbol);
                }
            }
        }
    }
    symbols.sort();
    symbols.dedup();
    symbols
}

fn folder_has_clips(dir: &Path) -> bool {
    fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(symbol_from_filename)
                .is_some()
        })
}

pub fn parse_speed_folder(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_suffix("wpm")?;
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::tempdir;

    #[test]
    fn parses_speed_folders() {
        assert_eq!(parse_speed_folder("20wpm"), Some(20));
        assert_eq!(parse_speed_folder("25WPM"), Some(25));
        assert_eq!(parse_speed_folder("flash"), None);
        assert_eq!(parse_speed_folder("wpm"), None);
    }

    #[test]
    fn discovers_speed_and_flash_packs() {
        let dir = tempdir().unwrap();
        let speed = dir.path().join("20wpm");
        let flash = speed.join("flash");
        fs::create_dir_all(&flash).unwrap();
        File::create(speed.join("morse_A.mp4")).unwrap();
        File::create(speed.join("morse_slash.mp4")).unwrap();
        File::create(flash.join("morse_A.mp4")).unwrap();
        File::create(dir.path().join("notes.txt")).unwrap();

        let scan = scan_media_root_with_source(dir.path(), false, false);
        assert_eq!(scan.speeds.len(), 1);
        assert_eq!(scan.speeds[0].id, "20wpm");
        assert!(scan.speeds[0].flash_available);
        assert!(scan.speeds[0].cw_symbols.contains(&"A".into()));
        assert!(scan.speeds[0].cw_symbols.contains(&"/".into()));
        assert_eq!(scan.speeds[0].flash_symbols, vec!["A".to_string()]);
    }

    #[test]
    fn falls_back_from_missing_flash_clip() {
        let dir = tempdir().unwrap();
        let speed = dir.path().join("20wpm");
        fs::create_dir_all(speed.join("flash")).unwrap();
        File::create(speed.join("morse_B.mp4")).unwrap();

        let clip = resolve_clip(dir.path(), "20wpm", "B", true).unwrap();
        assert!(clip.exists);
        assert!(clip.fallback);
        assert!(!clip.flash_used);
        assert!(clip.path.ends_with("morse_B.mp4"));
        assert!(!clip.path.contains(r"\\?\"));
    }

    #[test]
    fn strips_windows_verbatim_prefixes() {
        assert_eq!(
            strip_verbatim_prefix(r"\\?\C:\Program Files\MorseSight\media\20wpm\morse_A.mp4"),
            r"C:\Program Files\MorseSight\media\20wpm\morse_A.mp4"
        );
        assert_eq!(
            strip_verbatim_prefix(r"\\?\UNC\server\share\media\morse_A.mp4"),
            r"\\server\share\media\morse_A.mp4"
        );
        assert_eq!(
            strip_verbatim_prefix("/tmp/media/20wpm/morse_A.mp4"),
            "/tmp/media/20wpm/morse_A.mp4"
        );
    }

    #[test]
    fn bundled_20wpm_pack_resolves_49_cw_and_44_flash_clips() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("media");
        let found = find_bundled_media(None, Path::new(env!("CARGO_MANIFEST_DIR")))
            .expect("bundled media pack missing");
        assert_eq!(found, root);

        let scan = scan_media_root_with_source(&root, false, true);
        assert!(scan.using_bundled);
        let pack = scan
            .speeds
            .iter()
            .find(|pack| pack.id == "20wpm")
            .expect("20wpm pack missing");
        assert_eq!(pack.cw_symbols.len(), 49, "expected 49 base CW clips");
        assert_eq!(pack.flash_symbols.len(), 44, "expected 44 Luka flash clips");
        assert!(pack.flash_available);

        for symbol in &pack.cw_symbols {
            let clip = resolve_clip(&root, "20wpm", symbol, false).expect("CW resolve");
            assert!(clip.exists, "missing CW clip for {symbol}");
            assert!(
                Path::new(&clip.path).is_file(),
                "CW path did not resolve for {symbol}: {}",
                clip.path
            );
            assert!(!clip.path.contains(r"\\?\"));
        }

        for symbol in BASE_SYMBOLS {
            let clip = resolve_clip(&root, "20wpm", symbol, true).expect("flash resolve");
            assert!(clip.exists, "missing flash clip for {symbol}");
            assert!(clip.flash_used, "flash clip was not used for {symbol}");
            assert!(
                Path::new(&clip.path).is_file(),
                "flash path did not resolve for {symbol}: {}",
                clip.path
            );
        }
    }
}
