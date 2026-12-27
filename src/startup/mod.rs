use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, REG_VALUE_TYPE,
};

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const STARTUP_VALUE_NAME: &str = "Flow Mapper";
pub const STARTUP_MINIMIZED_FLAG: &str = "--minimized";

/// Build the HKCU Run command string that launches Flow Mapper minimized to the system tray.
pub fn startup_command_for_exe(exe: &std::path::Path) -> String {
    format!("\"{}\" {STARTUP_MINIMIZED_FLAG}", exe.display())
}

/// Returns true when CLI args request starting minimized to the system tray.
pub fn should_start_minimized<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|arg| {
        let a = arg.as_ref();
        a.eq_ignore_ascii_case(STARTUP_MINIMIZED_FLAG)
            || a.eq_ignore_ascii_case("--tray")
            || a.eq_ignore_ascii_case("--autostart")
    })
}

/// Read the current `Flow Mapper` Run registry value, if present.
fn read_run_value() -> Option<String> {
    let subkey = HSTRING::from(RUN_KEY_PATH);
    let value_name = HSTRING::from(STARTUP_VALUE_NAME);
    let mut hkey = HKEY::default();
    let open_res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if open_res != ERROR_SUCCESS {
        return None;
    }

    let mut data_len: u32 = 0;
    let mut val_type = REG_VALUE_TYPE::default();
    let query_res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut val_type),
            None,
            Some(&mut data_len),
        )
    };
    if query_res != ERROR_SUCCESS || data_len == 0 {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return None;
    }

    let mut buf = vec![0u8; data_len as usize];
    let query_res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            Some(&mut val_type),
            Some(buf.as_mut_ptr()),
            Some(&mut data_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if query_res != ERROR_SUCCESS {
        return None;
    }

    let units: Vec<u16> = buf[..data_len as usize]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

/// Check whether Flow Mapper is registered to launch at Windows sign-in.
pub fn is_run_at_startup_enabled() -> bool {
    read_run_value().is_some_and(|v| !v.trim().is_empty())
}

/// Upgrade an existing startup entry so it launches with `--minimized` to the system tray.
pub fn ensure_startup_uses_minimized_arg() {
    let Some(existing) = read_run_value() else {
        return;
    };
    if existing.trim().is_empty() || should_start_minimized(existing.split_whitespace()) {
        return;
    }
    let _ = set_run_at_startup(true);
}

/// Register or unregister Flow Mapper in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn set_run_at_startup(enabled: bool) -> Result<(), String> {
    let subkey = HSTRING::from(RUN_KEY_PATH);
    let value_name = HSTRING::from(STARTUP_VALUE_NAME);
    let mut hkey = HKEY::default();
    let open_res = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if open_res != ERROR_SUCCESS {
        return Err(format!("Could not open Windows Run registry key (code {})", open_res.0));
    }

    let result = if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Could not resolve executable path: {e}"))?;
        let command = startup_command_for_exe(&exe);
        let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = unsafe {
            std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2)
        };
        let res = unsafe {
            RegSetValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                Some(0),
                REG_SZ,
                Some(bytes),
            )
        };
        if res == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("Failed to write startup registry value (code {})", res.0))
        }
    } else {
        let res = unsafe { RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr())) };
        // ERROR_FILE_NOT_FOUND (2) is fine when already absent.
        if res == ERROR_SUCCESS || res.0 == 2 {
            Ok(())
        } else {
            Err(format!("Failed to remove startup registry value (code {})", res.0))
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_includes_minimized_flag() {
        let cmd = startup_command_for_exe(std::path::Path::new(r"C:\Apps\flow_mapper.exe"));
        assert_eq!(cmd, r#""C:\Apps\flow_mapper.exe" --minimized"#);
    }

    #[test]
    fn recognizes_minimized_flags_case_insensitively() {
        assert!(should_start_minimized(["flow_mapper.exe", "--minimized"]));
        assert!(should_start_minimized(["flow_mapper.exe", "--TRAY"]));
        assert!(should_start_minimized(["--autostart"]));
        assert!(!should_start_minimized(["flow_mapper.exe"]));
        assert!(!should_start_minimized(["flow_mapper.exe", "--verbose"]));
    }
}
