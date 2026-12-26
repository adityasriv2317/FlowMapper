use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

/// A game or application rule that automatically pauses Flow Mapper while running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRule {
    pub id: String,
    pub name: String,
    /// Lowercase executable filename (e.g. `"eldenring.exe"` or `"cs2.exe"`).
    pub exe_name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub source: String,
}

fn default_true() -> bool {
    true
}

impl GameRule {
    pub fn new(name: impl Into<String>, exe_name: impl Into<String>, source: impl Into<String>) -> Self {
        let clean_exe = normalize_exe_name(&exe_name.into());
        let name_str = name.into();
        let display = if name_str.trim().is_empty() {
            clean_exe.strip_suffix(".exe").unwrap_or(&clean_exe).to_string()
        } else {
            name_str.trim().to_string()
        };
        Self {
            id: clean_exe.clone(),
            name: display,
            exe_name: clean_exe,
            enabled: true,
            source: source.into(),
        }
    }
}

pub fn normalize_exe_name(input: &str) -> String {
    let trimmed = input.trim().trim_matches('"');
    let base = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed);
    let mut lower = base.to_lowercase();
    if !lower.is_empty() && !lower.ends_with(".exe") {
        lower.push_str(".exe");
    }
    lower
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GameGuardSnapshot {
    pub auto_pause_enabled: bool,
    pub active_game_name: Option<String>,
    pub active_game_exe: Option<String>,
    pub running_exe_names: BTreeSet<String>,
}

/// Snapshot all currently running process executable names (lowercased) using Win32 ToolHelp.
pub fn running_process_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return names;
    };
    if snap.is_invalid() {
        return names;
    }

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    if unsafe { Process32FirstW(snap, &mut entry) }.is_ok() {
        loop {
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            if end > 0 {
                let exe = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
                names.insert(exe);
            }
            if unsafe { Process32NextW(snap, &mut entry) }.is_err() {
                break;
            }
        }
    }

    unsafe {
        let _ = CloseHandle(snap);
    }
    names
}

/// Find the first enabled game rule whose executable is currently running.
pub fn find_active_game<'a>(rules: &'a [GameRule], running: &BTreeSet<String>) -> Option<&'a GameRule> {
    rules
        .iter()
        .find(|r| r.enabled && !r.exe_name.is_empty() && running.contains(&r.exe_name))
}

/// Scan installed Steam and Epic Games manifests to offer one-click game additions.
pub fn scan_installed_games() -> Vec<GameRule> {
    let mut found: Vec<GameRule> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();

    for rule in scan_steam_games() {
        if seen.insert(rule.exe_name.clone()) {
            found.push(rule);
        }
    }
    for rule in scan_epic_games() {
        if seen.insert(rule.exe_name.clone()) {
            found.push(rule);
        }
    }

    found.sort_by_key(|g| g.name.to_lowercase());
    found
}

fn scan_steam_games() -> Vec<GameRule> {
    let mut results = Vec::new();
    let mut steam_roots = vec![
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
    ];

    // Parse extra library folders from libraryfolders.vdf
    let mut library_paths: Vec<PathBuf> = Vec::new();
    for root in steam_roots.drain(..) {
        if root.join("steamapps").is_dir() {
            let vdf = root.join("steamapps").join("libraryfolders.vdf");
            library_paths.push(root.join("steamapps"));
            if let Ok(text) = fs::read_to_string(&vdf) {
                for line in text.lines() {
                    if let Some(val) = extract_vdf_value(line, "path") {
                        let clean = val.replace("\\\\", "\\");
                        let apps = PathBuf::from(clean).join("steamapps");
                        if apps.is_dir() && !library_paths.contains(&apps) {
                            library_paths.push(apps);
                        }
                    }
                }
            }
        }
    }

    for apps_dir in library_paths {
        let Ok(entries) = fs::read_dir(&apps_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let mut name = None;
            let mut installdir = None;
            for line in text.lines() {
                if name.is_none() {
                    name = extract_vdf_value(line, "name");
                }
                if installdir.is_none() {
                    installdir = extract_vdf_value(line, "installdir");
                }
            }
            let (Some(game_name), Some(dir_name)) = (name, installdir) else {
                continue;
            };
            let lower_name = game_name.to_lowercase();
            if lower_name.contains("steamworks common redistributables")
                || lower_name.contains("proton")
                || lower_name.contains("steam linux runtime")
            {
                continue;
            }
            let game_dir = apps_dir.join("common").join(dir_name);
            if let Some(exe) = pick_primary_exe(&game_dir) {
                results.push(GameRule::new(game_name, exe, "Steam"));
            }
        }
    }
    results
}

fn scan_epic_games() -> Vec<GameRule> {
    let mut results = Vec::new();
    let manifests = Path::new(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests");
    let Ok(entries) = fs::read_dir(manifests) else {
        return results;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(name) = val.get("DisplayName").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(exe) = val.get("LaunchExecutable").and_then(|v| v.as_str()) else {
            continue;
        };
        if !exe.is_empty() {
            results.push(GameRule::new(name, exe, "Epic Games"));
        }
    }
    results
}

fn extract_vdf_value(line: &str, key: &str) -> Option<String> {
    let trimmed = line.trim();
    let key_token = format!("\"{key}\"");
    let rest = trimmed.strip_prefix(&key_token)?.trim();
    let inner = rest.strip_prefix('"')?;
    let end = inner.find('"')?;
    Some(inner[..end].to_string())
}

fn pick_primary_exe(dir: &Path) -> Option<String> {
    if !dir.is_dir() {
        return None;
    }
    let ignored_tokens = [
        "unins", "crash", "redist", "setup", "install", "updater", "vc_redist", "dxsetup",
        "dotnet", "easyanticheat", "battleye", "report", "unitycrash", "ue4prereq", "ueprereq",
        "helper", "launcher_helper",
    ];

    let mut candidates: Vec<(u64, String)> = Vec::new();
    collect_exes_shallow(dir, 0, &ignored_tokens, &mut candidates);
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().next().map(|(_, name)| name)
}

fn collect_exes_shallow(
    dir: &Path,
    depth: usize,
    ignored_tokens: &[&str],
    out: &mut Vec<(u64, String)>,
) {
    if depth > 2 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let folder_low = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            if folder_low.contains("redist") || folder_low.contains("prereq") || folder_low == "engine" {
                continue;
            }
            collect_exes_shallow(&path, depth + 1, ignored_tokens, out);
        } else if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("exe")) == Some(true) {
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let low = name.to_lowercase();
            if ignored_tokens.iter().any(|tok| low.contains(tok)) {
                continue;
            }
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            out.push((size, low));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_matches_game_exes() {
        let r = GameRule::new("Elden Ring", r"C:\Games\ELDENRING.EXE", "Manual");
        assert_eq!(r.exe_name, "eldenring.exe");

        let r2 = GameRule::new("Counter-Strike 2", "cs2", "Manual");
        assert_eq!(r2.exe_name, "cs2.exe");

        let mut running = BTreeSet::new();
        running.insert("explorer.exe".to_string());
        assert!(find_active_game(&[r.clone(), r2.clone()], &running).is_none());

        running.insert("cs2.exe".to_string());
        assert_eq!(
            find_active_game(&[r, r2], &running).map(|g| g.name.as_str()),
            Some("Counter-Strike 2")
        );
    }

    #[test]
    fn parses_vdf_key_values() {
        assert_eq!(
            extract_vdf_value("    \"name\"        \"Hades II\"", "name").as_deref(),
            Some("Hades II")
        );
        assert!(extract_vdf_value("    \"appid\"   \"1234\"", "name").is_none());
    }
}
