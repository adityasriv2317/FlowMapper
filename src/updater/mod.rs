use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::thread;

use serde::Deserialize;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO_URL: &str = "https://github.com/adityasriv2317/FlowMapper";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/adityasriv2317/FlowMapper/releases";
pub const GITHUB_ISSUES_URL: &str = "https://github.com/adityasriv2317/FlowMapper/issues";
const GITHUB_API_HOST: &str = "api.github.com";
const GITHUB_API_PATH: &str = "/repos/adityasriv2317/FlowMapper/releases/latest";
const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub title: String,
    pub html_url: String,
    pub download_url: Option<String>,
    pub published_at: String,
    pub notes_preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate {
        latest_version: String,
        release_url: String,
    },
    UpdateAvailable(ReleaseInfo),
    NoReleasesYet,
    Error(String),
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self::Idle
    }
}

/// Shared handle that lets the UI poll update-check progress without blocking the WinUI thread.
#[derive(Clone, Default)]
pub struct UpdateChecker {
    status: Arc<Mutex<UpdateStatus>>,
}

impl UpdateChecker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self) -> UpdateStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or(UpdateStatus::Idle)
    }

    pub fn check_in_background(&self) {
        if let Ok(mut guard) = self.status.lock() {
            if matches!(*guard, UpdateStatus::Checking) {
                return;
            }
            *guard = UpdateStatus::Checking;
        }
        let shared = Arc::clone(&self.status);
        let _ = thread::Builder::new()
            .name("flow-mapper-updater".to_string())
            .spawn(move || {
                let result = fetch_latest_release();
                if let Ok(mut guard) = shared.lock() {
                    *guard = result;
                }
            });
    }
}

#[derive(Debug, Deserialize)]
struct GitHubReleasePayload {
    tag_name: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GitHubAssetPayload>,
}

#[derive(Debug, Deserialize)]
struct GitHubAssetPayload {
    #[serde(default)]
    name: String,
    #[serde(default)]
    browser_download_url: String,
}

fn fetch_latest_release() -> UpdateStatus {
    match http_get_github_json() {
        Ok((200, body)) => parse_release_response(&body, APP_VERSION),
        Ok((404, _)) => UpdateStatus::NoReleasesYet,
        Ok((403, _)) => UpdateStatus::Error(
            "GitHub API rate limit reached. Try again shortly or open the Releases page."
                .to_string(),
        ),
        Ok((code, _)) => UpdateStatus::Error(format!("GitHub returned HTTP {code}.")),
        Err(err) => UpdateStatus::Error(err),
    }
}

fn parse_release_response(json: &str, current_version: &str) -> UpdateStatus {
    let payload: GitHubReleasePayload = match serde_json::from_str(json) {
        Ok(p) => p,
        Err(err) => return UpdateStatus::Error(format!("Invalid release data: {err}")),
    };

    let latest = normalize_version(&payload.tag_name);
    let current = normalize_version(current_version);
    let html_url = if payload.html_url.trim().is_empty() {
        GITHUB_RELEASES_URL.to_string()
    } else {
        payload.html_url
    };

    if is_newer_version(&latest, &current) {
        let download_url = payload
            .assets
            .iter()
            .find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.ends_with(".exe") || n.contains("setup")
            })
            .or_else(|| payload.assets.first())
            .map(|a| a.browser_download_url.clone())
            .filter(|u| !u.is_empty());

        let title = if payload.name.trim().is_empty() {
            payload.tag_name.clone()
        } else {
            payload.name
        };

        let published_at = payload
            .published_at
            .split('T')
            .next()
            .unwrap_or("")
            .to_string();

        let notes_preview = truncate_notes(&payload.body, 220);

        UpdateStatus::UpdateAvailable(ReleaseInfo {
            tag_name: payload.tag_name,
            version: latest,
            title,
            html_url,
            download_url,
            published_at,
            notes_preview,
        })
    } else {
        UpdateStatus::UpToDate {
            latest_version: latest,
            release_url: html_url,
        }
    }
}

fn truncate_notes(body: &str, max_chars: usize) -> String {
    let cleaned = body
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if cleaned.chars().count() <= max_chars {
        cleaned
    } else {
        let mut s: String = cleaned.chars().take(max_chars).collect();
        s.push('…');
        s
    }
}

pub fn normalize_version(v: &str) -> String {
    v.trim()
        .trim_start_matches(|c: char| c == 'v' || c == 'V')
        .to_string()
}

fn parse_semver_core(v: &str) -> (u64, u64, u64, bool) {
    let norm = normalize_version(v);
    let (core, has_prerelease) = match norm.split_once('-') {
        Some((c, _)) => (c, true),
        None => (norm.as_str(), false),
    };
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch, has_prerelease)
}

pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    let (cmaj, cmin, cpat, cpre) = parse_semver_core(candidate);
    let (maj, min, pat, pre) = parse_semver_core(current);
    match (cmaj, cmin, cpat).cmp(&(maj, min, pat)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        // Stable release is newer than same-version prerelease (e.g. 0.4.0 > 0.4.0-beta.1)
        std::cmp::Ordering::Equal => !cpre && pre,
    }
}

struct InternetHandle(*mut c_void);

impl Drop for InternetHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn http_get_github_json() -> Result<(u32, String), String> {
    let ua = HSTRING::from(format!("FlowMapper/{APP_VERSION}"));
    let session_raw = unsafe {
        WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if session_raw.is_null() {
        return Err("Unable to initialize Windows HTTP client.".to_string());
    }
    let session = InternetHandle(session_raw);

    unsafe {
        let _ = WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10000);
    }

    let host = HSTRING::from(GITHUB_API_HOST);
    let connect_raw = unsafe { WinHttpConnect(session.0, PCWSTR(host.as_ptr()), 443, 0) };
    if connect_raw.is_null() {
        return Err("Could not connect to GitHub. Check your internet connection.".to_string());
    }
    let connect = InternetHandle(connect_raw);

    let path = HSTRING::from(GITHUB_API_PATH);
    let req_raw = unsafe {
        WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if req_raw.is_null() {
        return Err("Could not create HTTPS request to GitHub.".to_string());
    }
    let req = InternetHandle(req_raw);

    let headers: Vec<u16> = format!(
        "Accept: application/vnd.github+json\r\nUser-Agent: FlowMapper/{APP_VERSION}\r\n"
    )
    .encode_utf16()
    .collect();
    let send_ok = unsafe {
        WinHttpSendRequest(
            req.0,
            Some(&headers),
            None,
            0,
            0,
            0,
        )
    };
    if send_ok.is_err() {
        return Err("Unable to reach GitHub. Check your internet connection.".to_string());
    }

    let recv_ok = unsafe { WinHttpReceiveResponse(req.0, std::ptr::null_mut()) };
    if recv_ok.is_err() {
        return Err("No response received from GitHub.".to_string());
    }

    let mut status_code: u32 = 0;
    let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
    let _ = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status_code as *mut u32 as *mut c_void),
            &mut status_size,
            std::ptr::null_mut(),
        )
    };

    let mut body = Vec::new();
    loop {
        let mut available: u32 = 0;
        if unsafe { WinHttpQueryDataAvailable(req.0, &mut available) }.is_err() {
            break;
        }
        if available == 0 {
            break;
        }
        let chunk_len = available.min(16 * 1024) as usize;
        if body.len() + chunk_len > MAX_RESPONSE_BYTES {
            return Err("GitHub release response was unexpectedly large.".to_string());
        }
        let mut buf = vec![0u8; chunk_len];
        let mut read: u32 = 0;
        if unsafe { WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, chunk_len as u32, &mut read) }.is_err()
        {
            break;
        }
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buf[..read as usize]);
    }

    let text = String::from_utf8(body)
        .map_err(|_| "GitHub response was not valid UTF-8.".to_string())?;
    Ok((status_code, text))
}

/// Open a URL in the user's default Windows browser.
pub fn open_url(url: &str) -> Result<(), String> {
    let verb = HSTRING::from("open");
    let target = HSTRING::from(url);
    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        Err(format!("Failed to open link: {url}"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("v0.4.1", "0.4.0"));
        assert!(is_newer_version("0.5.0", "0.4.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.4.0", "0.4.0"));
        assert!(!is_newer_version("v0.3.9", "0.4.0"));
        assert!(is_newer_version("0.4.0", "0.4.0-beta.1"));
        assert!(!is_newer_version("0.4.0-beta.1", "0.4.0"));
    }

    #[test]
    fn parses_github_release_with_exe_asset() {
        let json = r#"{
            "tag_name": "v0.5.0",
            "name": "Flow Mapper v0.5.0",
            "html_url": "https://github.com/adityasriv2317/FlowMapper/releases/tag/v0.5.0",
            "published_at": "2026-12-27T10:00:00Z",
            "body": "Keyboard fixes\r\nAdded auto-updater",
            "assets": [
                {
                    "name": "FlowMapper-Setup-0.5.0.exe",
                    "browser_download_url": "https://github.com/adityasriv2317/FlowMapper/releases/download/v0.5.0/FlowMapper-Setup-0.5.0.exe"
                }
            ]
        }"#;
        match parse_release_response(json, "0.4.0") {
            UpdateStatus::UpdateAvailable(info) => {
                assert_eq!(info.version, "0.5.0");
                assert_eq!(info.published_at, "2026-12-27");
                assert!(info.download_url.unwrap().ends_with("FlowMapper-Setup-0.5.0.exe"));
            }
            other => panic!("expected UpdateAvailable, got {other:?}"),
        }

        match parse_release_response(json, "0.5.0") {
            UpdateStatus::UpToDate { latest_version, .. } => {
                assert_eq!(latest_version, "0.5.0");
            }
            other => panic!("expected UpToDate, got {other:?}"),
        }
    }
}
