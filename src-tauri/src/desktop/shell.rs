//! Shell integration is constrained to fixed actions. No executable
//! path or arbitrary URL is ever supplied by the webview or registry.
use diskshelf::Result;
use serde::Serialize;
use std::{collections::BTreeSet, os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{
    System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
    UI::{
        Shell::{SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};
use winreg::{
    enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY},
    RegKey,
};

pub fn show_item(path: &Path) -> Result<()> {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: this is a dedicated thread. The input string remains allocated
    // for both shell calls. The shell owns the PIDL until SHParseDisplayName
    // succeeds, at which point its caller must release it using CoTaskMemFree.
    let hr = unsafe {
        if CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32) < 0 {
            return Err("Could not initialize Windows Explorer".into());
        }
        let mut item = ptr::null_mut();
        let parsed = SHParseDisplayName(
            name.as_ptr(),
            ptr::null_mut(),
            &mut item,
            0,
            ptr::null_mut(),
        );
        let result = if parsed >= 0 && !item.is_null() {
            let hr = SHOpenFolderAndSelectItems(item, 0, ptr::null(), 0);
            CoTaskMemFree(item.cast());
            hr
        } else {
            -1
        };
        CoUninitialize();
        result
    };
    if hr < 0 {
        return Err("Windows could not reveal this item".into());
    }
    Ok(())
}

pub fn open_settings() -> Result<()> {
    // SAFETY: fixed, null-terminated Windows Settings URI and no parameters.
    let status = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            windows_sys::w!("ms-settings:appsfeatures"),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (status as isize) <= 32 {
        return Err("Windows settings unavailable".into());
    }
    Ok(())
}

#[derive(Serialize)]
pub struct AppInfo {
    name: String,
    publisher: String,
    version: String,
    location: String,
    installed: String,
    // EstimatedSize is an optional registry hint in KiB, never a measured size.
    bytes: Option<u64>,
}

pub fn apps() -> Result<Vec<AppInfo>> {
    let mut apps = Vec::new();
    let mut seen = BTreeSet::new();
    let mut accessible = false;
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let reg = RegKey::predef(hive);
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let Ok(key) = reg.open_subkey_with_flags(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
                KEY_READ | view,
            ) else {
                continue;
            };
            accessible = true;
            for id in key.enum_keys().flatten() {
                let Ok(app) = key.open_subkey_with_flags(&id, KEY_READ | view) else {
                    continue;
                };
                if app
                    .get_value::<u32, _>("SystemComponent")
                    .unwrap_or_default()
                    == 1
                {
                    continue;
                }
                let field = |name: &str| app.get_value::<String, _>(name).unwrap_or_default();
                let name = field("DisplayName");
                let version = field("DisplayVersion");
                let location = field("InstallLocation");
                if name.trim().is_empty()
                    || !seen.insert((name.clone(), version.clone(), location.clone()))
                {
                    continue;
                }
                apps.push(AppInfo {
                    name,
                    version,
                    location,
                    publisher: field("Publisher"),
                    installed: field("InstallDate"),
                    bytes: app
                        .get_value::<u32, _>("EstimatedSize")
                        .ok()
                        .filter(|&kb| kb > 0)
                        .map(|kb| u64::from(kb) * 1024),
                });
            }
        }
    }
    if !accessible {
        return Err("Could not read installed app information".into());
    }
    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    Ok(apps)
}
pub fn recycle_info() -> Result<[i64; 2]> {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: null requests all local drives and info has the documented size.
    if unsafe { SHQueryRecycleBinW(ptr::null(), &mut info) } < 0 {
        return Err("Recycle Bin unavailable".into());
    }
    Ok([info.i64NumItems, info.i64Size])
}
pub fn open_recycle() -> Result<()> {
    // SAFETY: fixed Shell namespace. Windows owns the confirmation and selection.
    let status = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            ptr::null(),
            windows_sys::w!("shell:RecycleBinFolder"),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if status as isize <= 32 {
        return Err("Recycle Bin unavailable".into());
    }
    Ok(())
}
