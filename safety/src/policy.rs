use super::Check;
use std::{
    fs::{self, File, Metadata},
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

/// The process TEMP environment variable can point at an arbitrary folder.
/// Constrain the rule to a Windows Known Folder and never create it.
#[cfg(windows)]
pub(super) fn local_temp() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr};
    use windows_sys::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
    };
    let mut out = ptr::null_mut();
    // SAFETY: on success the shell returns an allocated, nul-terminated wide
    // string. Copy it before releasing that allocation, including on failure.
    unsafe {
        let hr = SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, ptr::null_mut(), &mut out);
        let path = if hr >= 0 && !out.is_null() {
            let mut len = 0;
            while *out.add(len) != 0 {
                len += 1;
            }
            Some(
                PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(out, len)))
                    .join("Temp"),
            )
        } else {
            None
        };
        CoTaskMemFree(out.cast());
        path
    }
}

#[cfg(not(windows))]
pub(super) fn local_temp() -> Option<PathBuf> {
    None
}

pub(super) fn key(path: &Path) -> PathBuf {
    let text = path.to_string_lossy().to_lowercase();
    #[cfg(windows)]
    let text = text.trim_start_matches(r"\\?\").replace('/', "\\");
    PathBuf::from(text)
}

fn reserved(name: &str) -> bool {
    let head = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    matches!(
        head.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["LPT", "COM"].iter().any(|prefix| {
        head.strip_prefix(prefix).is_some_and(|s| {
            s.chars().count() == 1 && s.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))
        })
    })
}

pub(super) fn syntax(path: &Path) -> Check<()> {
    if !path.is_absolute() || path.to_str().is_none() {
        return Err("outside_scope");
    }
    #[cfg(windows)]
    if let Some(Component::Prefix(prefix)) = path.components().next() {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        let letter = match prefix.kind() {
            std::path::Prefix::Disk(c) | std::path::Prefix::VerbatimDisk(c) => c,
            _ => return Err("outside_scope"),
        };
        let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
        // SAFETY: the fixed-size drive root is NUL-terminated. Only local
        // removable (2) and fixed (3) drives can participate in a plan.
        if !matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3) {
            return Err("outside_scope");
        }
    }
    for component in path.components() {
        match component {
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                if name.ends_with([' ', '.'])
                    || name.contains([':', '*', '?', '"', '<', '>', '|', '\\'])
                    || name.chars().any(char::is_control)
                    || reserved(&name)
                {
                    return Err("outside_scope");
                }
            }
            Component::RootDir => {}
            #[cfg(windows)]
            Component::Prefix(p)
                if matches!(
                    p.kind(),
                    std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
                ) => {}
            _ => return Err("outside_scope"),
        }
    }
    Ok(())
}

pub(crate) fn is_system_temp(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        system_temp().is_some_and(|p| key(&p) == key(dir))
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        false
    }
}
#[cfg(windows)]
pub(crate) fn system_temp() -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768];
    // SAFETY: the supplied length is the number of writable UTF-16 units.
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW(
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    Some(PathBuf::from(String::from_utf16(&buf[..n]).ok()?).join("Temp"))
}

fn protected_name(name: &str, local_temp: bool) -> bool {
    matches!(
        name,
        "windows"
            | "windows.old"
            | "system32"
            | "syswow64"
            | "winsxs"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "windowsapps"
            | "driverstore"
            | "boot"
            | "efi"
            | "recovery"
            | "system volume information"
            | "$recycle.bin"
            | "$windows.~bt"
            | "$windows.~ws"
            | "pagefile.sys"
            | "hiberfil.sys"
            | "swapfile.sys"
            | "bootmgr"
            | "ntuser.dat"
            | "steamapps"
            | "xboxgames"
            | "epic games"
            | "saved games"
            | "node_modules"
            | ".git"
            | ".ssh"
            | ".gnupg"
            | "cookies"
            | "login data"
            | "history"
            | "bookmarks"
            | "profiles"
    ) || (name == "appdata" && !local_temp)
        || name.ends_with(".sys")
        || name.ends_with(".dll")
}

/// Check each ancestor in order before descending into it. Canonicalization
/// alone would hide junctions into another part of the authorized subtree.
pub(super) fn chain(
    path: &Path,
    protected: &[PathBuf],
    temp: Option<&Path>,
    allow_missing: bool,
) -> Check<()> {
    syntax(path)?;
    let lower = key(path);
    if protected.iter().any(|p| lower.starts_with(key(p))) {
        return Err("protected");
    }
    let system_temp = temp.is_some_and(|t| is_system_temp(t) && lower.starts_with(key(t)));
    if lower.iter().any(|name| {
        !(system_temp && name == "windows")
            && protected_name(&name.to_string_lossy(), temp.is_some())
    }) {
        return Err("protected");
    }
    for ancestor in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        match fs::symlink_metadata(ancestor) {
            Ok(meta) => {
                safe_kind(&meta)?;
                if ancestor != path && !meta.is_dir() {
                    return Err("unavailable");
                }
            }
            Err(e) if allow_missing && e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err("unavailable"),
        }
        #[cfg(windows)]
        if key(&fs::canonicalize(ancestor).map_err(|_| "unavailable")?) != key(ancestor) {
            return Err("link"); // includes legacy 8.3 aliases
        }
    }
    Ok(())
}

pub(super) fn safe_kind(meta: &Metadata) -> Check<()> {
    if meta.file_type().is_symlink() {
        return Err("link");
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        let bits = meta.file_attributes();
        if bits
            & (FILE_ATTRIBUTE_REPARSE_POINT
                | FILE_ATTRIBUTE_OFFLINE
                | FILE_ATTRIBUTE_RECALL_ON_OPEN
                | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
            != 0
        {
            return Err("link");
        }
        // AppData itself is hidden. Exclude hidden files, not the parent folder.
        if bits & (FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_HIDDEN) != 0 && meta.is_file() {
            return Err("protected");
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(super) fn identity(file: &File) -> Check<(u64, u128)> {
    use std::{mem::size_of_val, os::windows::io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::*;
    let mut basic = BY_HANDLE_FILE_INFORMATION::default();
    let mut info = FILE_ID_INFO::default();
    // SAFETY: both buffers have the required layout and a live handle is borrowed.
    unsafe {
        if GetFileInformationByHandle(file.as_raw_handle(), &mut basic) == 0
            || GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                std::ptr::addr_of_mut!(info).cast(),
                size_of_val(&info) as u32,
            ) == 0
        {
            return Err("unavailable");
        }
    }
    if basic.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY == 0 && basic.nNumberOfLinks != 1 {
        return Err("link");
    }
    Ok((
        info.VolumeSerialNumber,
        u128::from_le_bytes(info.FileId.Identifier),
    ))
}

#[cfg(unix)]
pub(super) fn identity(file: &File) -> Check<(u64, u128)> {
    use std::os::unix::fs::MetadataExt;
    let m = file.metadata().map_err(|_| "unavailable")?;
    if m.is_file() && m.nlink() != 1 {
        return Err("link");
    }
    Ok((m.dev(), m.ino() as u128))
}

/// Resolve the live handle before reading any file content. A swap of a
/// parent directory after the walk must not disclose content across roots.
#[cfg(windows)]
pub(super) fn check_handle(file: &File, expected: &Path) -> Check<()> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, io::AsRawHandle},
    };
    use windows_sys::Win32::Storage::FileSystem::GetFinalPathNameByHandleW;
    let mut name = vec![0u16; 32768];
    // SAFETY: the live handle is borrowed and the buffer length is in UTF-16 units.
    let n = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            name.as_mut_ptr(),
            name.len() as u32,
            0,
        )
    } as usize;
    if n == 0 || n >= name.len() {
        return Err("unavailable");
    }
    let actual = PathBuf::from(OsString::from_wide(&name[..n]));
    if key(&actual) != key(expected) {
        return Err("link");
    }
    Ok(())
}

pub(super) fn open_source(
    root: &Path,
    path: &Path,
    protected: &[PathBuf],
    temp: Option<&Path>,
) -> Check<File> {
    syntax(root)?;
    if !path.starts_with(root) {
        return Err("outside_scope");
    }
    chain(path, protected, temp, false)?;
    let meta = fs::symlink_metadata(path).map_err(|_| "unavailable")?;
    if !meta.is_file() {
        return Err("unavailable");
    }
    if meta.permissions().readonly() {
        return Err("protected");
    }
    let mut opts = File::options();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL)
            .share_mode(FILE_SHARE_READ);
    }
    let file = opts.read(true).open(path).map_err(|_| "unavailable")?;
    #[cfg(windows)]
    check_handle(&file, path)?;
    let checked = file.metadata().map_err(|_| "unavailable")?;
    safe_kind(&checked)?;
    if !checked.is_file() || checked.len() != meta.len() {
        return Err("unavailable");
    }
    identity(&file)?;
    Ok(file)
}

pub(super) fn check_target(base: &Path, dest: &Path, protected: &[PathBuf]) -> Check<()> {
    if !dest.starts_with(base) || !base.is_absolute() {
        return Err("invalid_target");
    }
    chain(base, protected, None, false).map_err(|why| {
        if why == "unavailable" {
            "invalid_target"
        } else {
            why
        }
    })?;
    if !base.is_dir() {
        return Err("invalid_target");
    }
    chain(dest, protected, None, true)?;
    match fs::symlink_metadata(dest) {
        Ok(_) => Err("conflict"),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err("invalid_target"),
    }
}
