use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const STARTUP_VALUE_NAME: &str = "Flow Mapper";

/// Check whether Flow Mapper is registered to launch at Windows sign-in.
pub fn is_run_at_startup_enabled() -> bool {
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
        return false;
    }
    let mut data_len: u32 = 0;
    let query_res = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            None,
            Some(&mut data_len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    query_res == ERROR_SUCCESS && data_len > 0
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
        let quoted = format!("\"{}\"", exe.display());
        let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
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
