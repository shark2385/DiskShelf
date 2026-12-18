//! Windows handle operations. Shell recycling is restricted to the lab.
use super::deny;
use crate::policy;
use std::{
    fs::File,
    io,
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::Path,
    ptr::{self, null_mut},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, GENERIC_READ, GENERIC_WRITE},
    Security::{
        Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
        EqualSid, GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, TOKEN_QUERY,
        TOKEN_USER,
    },
    Storage::FileSystem::*,
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Keep directory handles alive, denying new delete/write opens while the
/// operation is committed. Fail if another writer already has a handle.
pub fn pin(dir: &Path) -> io::Result<Vec<File>> {
    policy::syntax(dir).map_err(deny)?;
    let mut pins = vec![];
    for d in dir.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let f = File::options()
            .access_mode(FILE_READ_ATTRIBUTES)
            .custom_flags(
                FILE_FLAG_BACKUP_SEMANTICS
                    | FILE_FLAG_OPEN_REPARSE_POINT
                    | FILE_FLAG_OPEN_NO_RECALL,
            )
            .share_mode(FILE_SHARE_READ)
            .open(d)?;
        let m = f.metadata()?;
        policy::safe_kind(&m).map_err(deny)?;
        if !m.is_dir() {
            return Err(deny("expected a directory"));
        }
        pins.push(f);
    }
    Ok(pins)
}

pub(super) fn check_owner(f: &File) -> io::Result<()> {
    let mut token = null_mut();
    let mut descriptor = null_mut();
    let mut owner = null_mut();
    let mut bytes = 0;
    // TOKEN_USER followed by a SID. The buffer is pointer-aligned and large
    // enough for SECURITY_MAX_SID_SIZE. A longer result fails closed.
    let mut user = [0usize; 64];
    // SAFETY: the token and security descriptor remain alive while their SID
    // pointers are compared. Each owned Windows resource is released once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let got_user = GetTokenInformation(
            token,
            TokenUser,
            user.as_mut_ptr().cast(),
            size_of_val(&user) as u32,
            &mut bytes,
        );
        CloseHandle(token);
        if got_user == 0 || bytes < size_of::<TOKEN_USER>() as u32 {
            return Err(deny("no user SID"));
        }
        let status = GetSecurityInfo(
            f.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let sid = (*user.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        let ok = !owner.is_null() && !sid.is_null() && EqualSid(owner, sid) != 0;
        LocalFree(descriptor);
        if !ok {
            return Err(deny("file belongs to another account"));
        }
    }
    Ok(())
}

pub fn exclusive(path: &Path) -> io::Result<File> {
    exclusive_item(path, false)
}
pub fn exclusive_item(path: &Path, dir: bool) -> io::Result<File> {
    let f = File::options()
        .access_mode(GENERIC_READ | DELETE)
        .share_mode(if dir { FILE_SHARE_READ } else { 0 })
        .custom_flags(
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_BACKUP_SEMANTICS,
        )
        .open(path)?;
    policy::check_handle(&f, path).map_err(deny)?;
    check_owner(&f)?;
    let m = f.metadata()?;
    policy::safe_kind(&m).map_err(deny)?;
    if m.is_dir() != dir {
        return Err(deny("type changed"));
    }
    if m.file_attributes() & (FILE_ATTRIBUTE_ENCRYPTED | FILE_ATTRIBUTE_SPARSE_FILE) != 0 {
        return Err(deny("unsupported file attributes"));
    }
    Ok(f)
}
pub fn require_single_stream(f: &File) -> io::Result<()> {
    // No stripping of ADS (including Mark of the Web) during migration.
    let mut streams = [0u64; 256];
    // SAFETY: buffer is at least the size and alignment of FILE_STREAM_INFO.
    unsafe {
        if GetFileInformationByHandleEx(
            f.as_raw_handle(),
            FileStreamInfo,
            streams.as_mut_ptr().cast(),
            size_of_val(&streams) as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let entry = &*streams.as_ptr().cast::<FILE_STREAM_INFO>();
        if entry.NextEntryOffset != 0 || entry.StreamNameLength != 14 {
            return Err(deny("alternate data streams"));
        }
    }
    Ok(())
}

pub fn create(path: &Path) -> io::Result<File> {
    File::options()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
        .open(path)
}

pub fn free(dir: &Path) -> io::Result<u64> {
    let mut available = 0;
    // SAFETY: the wide path is NUL-terminated and lives through the call.
    unsafe {
        if GetDiskFreeSpaceExW(wide(dir).as_ptr(), &mut available, null_mut(), null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(available)
}

pub fn rename(f: &File, _from: &Path, to: &Path) -> io::Result<()> {
    policy::identity(f).map_err(deny)?;
    let dest = wide(to);
    let bytes = size_of::<FILE_RENAME_INFO>() + size_of_val(&dest[..]);
    if bytes > 128 * 1024 {
        return Err(deny("path too long"));
    }
    let mut buf = vec![0u64; bytes.div_ceil(8)];
    // SAFETY: the zeroed, u64-aligned buffer includes space for the variable
    // UTF-16 tail. ReplaceIfExists stays false. Source is the exclusive handle.
    unsafe {
        let info = buf.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        (*info).FileNameLength = ((dest.len() - 1) * 2) as u32;
        ptr::copy_nonoverlapping(
            dest.as_ptr(),
            ptr::addr_of_mut!((*info).FileName).cast(),
            dest.len(),
        );
        if SetFileInformationByHandle(f.as_raw_handle(), FileRenameInfo, info.cast(), bytes as u32)
            == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Run only on an STA thread, after a private recovery copy is verified.
/// The shell resolves a path rather than accepting the locked source handle.
/// This gap explicitly prevents promotion of this adapter to the product.
#[cfg(feature = "experimental-operations")]
pub fn recycle(file: File, path: &Path) -> io::Result<()> {
    use windows::{
        core::PCWSTR,
        Win32::{System::Com::*, UI::Shell::*},
    };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: constructed only after a successful CoInitializeEx.
            unsafe {
                CoUninitialize();
            }
        }
    }
    // SAFETY: all COM objects are used and dropped on the initializing thread.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(io::Error::other)?;
        let _apartment = Apartment;
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)
            .map_err(io::Error::other)?;
        op.SetOperationFlags(FOFX_RECYCLEONDELETE | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING)
            .map_err(io::Error::other)?;
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(wide(path).as_ptr()), None)
            .map_err(io::Error::other)?;
        op.DeleteItem(&item, None).map_err(io::Error::other)?;
        drop(file);
        op.PerformOperations().map_err(io::Error::other)?;
        if op
            .GetAnyOperationsAborted()
            .map_err(io::Error::other)?
            .as_bool()
            || path.try_exists()?
        {
            return Err(io::Error::other("shell did not finish recycling"));
        }
    }
    Ok(())
}
pub fn dispose(file: File, path: &Path) -> io::Result<()> {
    policy::identity(&file).map_err(deny)?;
    policy::check_handle(&file, path).map_err(deny)?;
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: the exclusive, verified handle names the quarantined object.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&info as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    drop(file);
    if path.try_exists()? {
        return Err(deny("pending deletion"));
    }
    Ok(())
}
pub fn empty(file: &File, _path: &Path) -> io::Result<bool> {
    use windows_sys::Win32::Foundation::ERROR_NO_MORE_FILES;
    let mut data = [0u64; 1024];
    let mut class = FileIdBothDirectoryRestartInfo;
    loop {
        // SAFETY: data is eight-byte aligned. Check each offset before reading
        // the fixed header. Do not open another, sharing-incompatible handle.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                class,
                data.as_mut_ptr().cast(),
                size_of_val(&data) as u32,
            )
        };
        if ok == 0 {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                Ok(true)
            } else {
                Err(e)
            };
        }
        class = FileIdBothDirectoryInfo;
        let mut offset = 0usize;
        loop {
            if !offset.is_multiple_of(8)
                || offset + size_of::<FILE_ID_BOTH_DIR_INFO>() > size_of_val(&data)
            {
                return Err(deny("invalid directory entry"));
            }
            // SAFETY: validated size and alignment above. Only read one or two
            // characters, both within the header including trailing padding.
            unsafe {
                let entry = &*data
                    .as_ptr()
                    .cast::<u8>()
                    .add(offset)
                    .cast::<FILE_ID_BOTH_DIR_INFO>();
                let name = ptr::addr_of!(entry.FileName).cast::<u16>();
                if !(entry.FileNameLength == 2 && *name == 46
                    || entry.FileNameLength == 4 && *name == 46 && *name.add(1) == 46)
                {
                    return Ok(false);
                }
                if entry.NextEntryOffset == 0 {
                    break;
                }
                offset += entry.NextEntryOffset as usize;
            }
        }
    }
}
