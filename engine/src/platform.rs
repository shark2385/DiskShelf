//! Metadata and identity are obtained from the same handle used for reading.
//! Reparse/offline entries are omitted before opening for data access.
use crate::{seconds, Volume};
pub use os::{blocked, volumes};
use std::{
    fs::{File, Metadata},
    io,
    path::Path,
};

pub struct Physical {
    pub id: String,
    pub links: u64,
    pub allocated: Option<u64>,
    pub len: u64,
    pub modified: u64,
    pub created: u64,
    pub stamp: String,
}
pub fn inspect(file: &File) -> io::Result<Physical> {
    let meta = file.metadata()?;
    if !meta.is_file() || blocked(&meta) {
        return Err(io::Error::other("Unsupported file"));
    }
    let (id, links, allocated) = os::identity(file, &meta)?;
    let last = meta.modified()?;
    Ok(Physical {
        id,
        links,
        allocated,
        len: meta.len(),
        modified: seconds(last),
        created: meta.created().map(seconds).unwrap_or_default(),
        stamp: format!(
            "{}:{}",
            meta.len(),
            last.duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ),
    })
}

pub fn open(path: &Path) -> io::Result<(File, Physical)> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || blocked(&meta) {
        return Err(io::Error::other("Unsupported file"));
    }
    let file = os::open(path)?;
    os::verify_location(&file, path)?;
    let physical = inspect(&file)?;
    Ok((file, physical))
}

/// Refuse links in the selected root and any replaced ancestor of a duplicate.
pub fn check_ancestors(path: &Path) -> io::Result<()> {
    // Validate from the root down, never probing below a known reparse point.
    let ancestors: Vec<_> = path.ancestors().collect();
    for parent in ancestors.into_iter().rev() {
        let meta = parent.symlink_metadata()?;
        if !meta.is_dir() || blocked(&meta) {
            return Err(io::Error::other("Not a plain directory"));
        }
    }
    Ok(())
}

#[cfg(unix)]
mod os {
    use super::*;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    pub fn blocked(m: &Metadata) -> bool {
        m.file_type().is_symlink()
    }
    pub fn open(p: &Path) -> io::Result<File> {
        File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(p)
    }
    #[cfg(target_os = "linux")]
    pub fn verify_location(file: &File, path: &Path) -> io::Result<()> {
        use std::os::fd::AsRawFd;
        let resolved = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
        if resolved != path {
            return Err(io::Error::other("Ancestor redirection"));
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    pub fn verify_location(_file: &File, path: &Path) -> io::Result<()> {
        if path.canonicalize()? != path {
            return Err(io::Error::other("Ancestor redirection"));
        }
        Ok(())
    }

    pub fn identity(_: &File, m: &Metadata) -> io::Result<(String, u64, Option<u64>)> {
        Ok((
            format!("{}:{}", m.dev(), m.ino()),
            m.nlink(),
            m.blocks().checked_mul(512),
        ))
    }
    pub fn volumes() -> anyhow::Result<Vec<Volume>> {
        let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: NUL-terminated static root and valid output storage. POSIX
        // guarantees the complete struct is initialized when statvfs returns 0.
        let info = unsafe {
            if libc::statvfs(c"/".as_ptr(), stat.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error().into());
            }
            stat.assume_init()
        };
        let fs = std::fs::read_to_string("/proc/self/mounts")
            .ok()
            .and_then(|mounts| {
                mounts.lines().find_map(|line| {
                    let mut parts = line.split_whitespace();
                    if parts.nth(1) == Some("/") {
                        parts.next().map(str::to_owned)
                    } else {
                        None
                    }
                })
            })
            .unwrap_or_default();
        Ok(vec![Volume {
            identity: format!("posix-{}-{}", info.f_fsid, info.f_blocks),
            root: "/".into(),
            label: "/".into(),
            fs,
            total: info.f_blocks.saturating_mul(info.f_frsize),
            free: info.f_bavail.saturating_mul(info.f_frsize),
        }])
    }
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::{
        os::windows::{
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawHandle,
        },
        ptr::null_mut,
    };
    use windows_sys::Win32::Storage::FileSystem::*;

    pub fn blocked(m: &Metadata) -> bool {
        const OFFLINE: u32 = FILE_ATTRIBUTE_REPARSE_POINT
            | FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_UNPINNED;
        m.file_attributes() & OFFLINE != 0
    }
    pub fn open(p: &Path) -> io::Result<File> {
        File::options()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL)
            .open(p)
    }
    // Some compatibility layers impose MAX_PATH inside GetFinalPathNameByHandleW.
    // In that case still verify the volume and the complete handle-relative name.
    fn verify_long_path(file: &File, path: &Path) -> io::Result<()> {
        let original = path
            .to_str()
            .ok_or_else(|| io::Error::other("Invalid path"))?;
        let expected = original
            .strip_prefix(r"\\?\")
            .unwrap_or(original)
            .replace('/', r"\");
        let bytes = expected.as_bytes();
        if !matches!(bytes, [b'A'..=b'Z' | b'a'..=b'z', b':', b'\\', ..]) {
            return Err(io::Error::other("Expected a local drive"));
        }
        let drive = [u16::from(bytes[0]), 58, 92, 0];
        let mut serial = 0;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // DWORD-aligned FILE_NAME_INFO with room for a 32K UTF-16 path.
        let mut buffer = vec![0u32; 16385];
        // SAFETY: the handle is borrowed, the drive string is terminated and
        // the output buffer length is supplied in bytes to the filesystem API.
        unsafe {
            if GetVolumeInformationW(
                drive.as_ptr(),
                null_mut(),
                0,
                &mut serial,
                null_mut(),
                null_mut(),
                null_mut(),
                0,
            ) == 0
                || GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0
                || GetFileInformationByHandleEx(
                    file.as_raw_handle(),
                    FileNameInfo,
                    buffer.as_mut_ptr().cast(),
                    (buffer.len() * 4) as u32,
                ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let len = buffer[0] as usize;
        if serial != info.dwVolumeSerialNumber
            || len > (buffer.len() - 1) * 4
            || !len.is_multiple_of(2)
        {
            return Err(io::Error::other("Invalid volume or file name"));
        }
        let wide = buffer[1..]
            .iter()
            .flat_map(|&x| [x as u16, (x >> 16) as u16])
            .take(len / 2)
            .collect::<Vec<_>>();
        let actual = String::from_utf16(&wide).map_err(|_| io::Error::other("Invalid Unicode"))?;
        if expected[2..] != actual {
            return Err(io::Error::other("Ancestor redirection"));
        }
        super::check_ancestors(path.parent().ok_or_else(|| io::Error::other("No parent"))?)
    }

    // Check the actual handle before reading even the signature bytes. A
    // parent may have turned into a junction after its enumeration.
    pub fn verify_location(file: &File, path: &Path) -> io::Result<()> {
        let mut wide = vec![0u16; 512];
        loop {
            // SAFETY: borrowed file handle and writable, bounded UTF-16 array.
            let n = unsafe {
                GetFinalPathNameByHandleW(
                    file.as_raw_handle(),
                    wide.as_mut_ptr(),
                    wide.len() as u32,
                    VOLUME_NAME_DOS,
                )
            } as usize;
            if n == 0
                && io::Error::last_os_error().raw_os_error()
                    == Some(windows_sys::Win32::Foundation::ERROR_MORE_DATA as i32)
            {
                return verify_long_path(file, path);
            }
            if n == 0 || n > 32768 {
                return Err(io::Error::last_os_error());
            }
            if n >= wide.len() {
                wide.resize(n + 1, 0);
                continue;
            }
            wide.truncate(n);
            break;
        }
        fn normalized(path: &str) -> String {
            path.strip_prefix(r"\\?\")
                .unwrap_or(path)
                .replace('/', r"\")
                .to_lowercase()
        }
        let resolved =
            String::from_utf16(&wide).map_err(|_| io::Error::other("Invalid Unicode path"))?;
        if normalized(&resolved) != normalized(&path.to_string_lossy()) {
            return Err(io::Error::other("Ancestor redirection"));
        }
        Ok(())
    }

    pub fn identity(file: &File, m: &Metadata) -> io::Result<(String, u64, Option<u64>)> {
        let handle = file.as_raw_handle();
        // SAFETY: every call pairs a compile-time info class with its exact
        // Windows structure. The file and mutable result outlive each call.
        macro_rules! get {
            ($ty:ty, $class:ident) => {{
                let mut data = <$ty>::default();
                let ok = unsafe {
                    GetFileInformationByHandleEx(
                        handle,
                        $class,
                        (&mut data as *mut $ty).cast(),
                        std::mem::size_of::<$ty>() as u32,
                    )
                };
                (ok != 0).then_some(data)
            }};
        }
        let standard =
            get!(FILE_STANDARD_INFO, FileStandardInfo).ok_or_else(io::Error::last_os_error)?;
        if standard.DeletePending || standard.Directory {
            return Err(io::Error::other("Unavailable file"));
        }
        let id = if let Some(i) = get!(FILE_ID_INFO, FileIdInfo) {
            format!(
                "{}:{:032x}",
                i.VolumeSerialNumber,
                u128::from_le_bytes(i.FileId.Identifier)
            )
        } else {
            let mut legacy = BY_HANDLE_FILE_INFORMATION::default();
            // SAFETY: valid borrowed handle and initialized output buffer.
            if unsafe { GetFileInformationByHandle(handle, &mut legacy) } == 0 {
                return Err(io::Error::last_os_error());
            }
            format!(
                "{}:{:08x}{:08x}",
                legacy.dwVolumeSerialNumber, legacy.nFileIndexHigh, legacy.nFileIndexLow
            )
        };
        let allocated = if m.file_attributes()
            & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE)
            != 0
        {
            get!(FILE_COMPRESSION_INFO, FileCompressionInfo)
                .and_then(|data| data.CompressedFileSize.try_into().ok())
        } else {
            standard.AllocationSize.try_into().ok()
        };
        Ok((id, u64::from(standard.NumberOfLinks), allocated))
    }

    fn decode(wide: &[u16]) -> String {
        String::from_utf16_lossy(&wide[..wide.iter().position(|&x| x == 0).unwrap_or(wide.len())])
    }
    pub fn volumes() -> anyhow::Result<Vec<Volume>> {
        // SAFETY: no input or output pointers.
        let mask = unsafe { GetLogicalDrives() };
        if mask == 0 {
            return Err(io::Error::last_os_error().into());
        }
        let mut result = vec![];
        for index in 0..26 {
            if mask & (1 << index) == 0 {
                continue;
            }
            let drive = [u16::from(b'A' + index), b':' as u16, b'\\' as u16, 0];
            // SAFETY: drive is a valid NUL-terminated local root.
            // Only fixed, removable, optical and RAM volumes. Never probe mapped network drives.
            if !matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 5 | 6) {
                continue;
            }
            let mut label = [0u16; 261];
            let mut guid = [0u16; 64];
            let mut serial = 0u32;
            let mut fs = [0u16; 261];
            let mut total = 0;
            let mut free = 0;
            // SAFETY: drive is terminated, pointers are null for optional
            // outputs, otherwise buffers have the exact advertised capacities.
            unsafe {
                if GetDiskFreeSpaceExW(drive.as_ptr(), &mut free, &mut total, null_mut()) == 0 {
                    continue;
                }
                GetVolumeInformationW(
                    drive.as_ptr(),
                    label.as_mut_ptr(),
                    label.len() as u32,
                    &mut serial,
                    null_mut(),
                    null_mut(),
                    fs.as_mut_ptr(),
                    fs.len() as u32,
                );
                if GetVolumeNameForVolumeMountPointW(
                    drive.as_ptr(),
                    guid.as_mut_ptr(),
                    guid.len() as u32,
                ) == 0
                {
                    guid.fill(0);
                }
            }
            result.push(Volume {
                identity: if serial == 0 && guid[0] == 0 {
                    String::new()
                } else {
                    format!("{}:{serial:08x}:{total}", decode(&guid))
                },
                root: decode(&drive),
                label: decode(&label),
                fs: decode(&fs),
                total,
                free,
            });
        }
        Ok(result)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn reads_plain_file_by_its_verified_handle() {
        let fixture = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let path = fixture.path().join("样本.txt");
        std::fs::write(&path, b"fixture").unwrap();
        let (_, physical) = open(&path).unwrap_or_else(|error| {
            panic!(
                "could not open checkout fixture {} (resolved: {:?}): {error}",
                path.display(),
                path.canonicalize()
            )
        });
        assert_eq!(physical.len, 7);
        assert_eq!(physical.links, 1);
    }
}
