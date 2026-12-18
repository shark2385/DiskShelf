//! Test adapter only. There is no production Unix file-operation API.
use super::{deny, parent};
use rustix::fs::{renameat_with, statvfs, RenameFlags};
use std::{
    fs::File,
    io,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub fn pin(dir: &Path) -> io::Result<File> {
    File::open(dir)
}

pub fn exclusive(path: &Path) -> io::Result<File> {
    exclusive_item(path, false)
}
pub fn exclusive_item(path: &Path, dir: bool) -> io::Result<File> {
    let f = File::open(path)?;
    if f.metadata()?.is_dir() != dir || f.metadata()?.uid() != rustix::process::getuid().as_raw() {
        return Err(deny("wrong owner"));
    }
    f.try_lock()?;
    Ok(f)
}

pub fn create(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

pub fn free(dir: &Path) -> io::Result<u64> {
    let st = statvfs(dir)?;
    Ok(st.f_bavail.saturating_mul(st.f_frsize))
}

pub fn rename(handle: &File, from: &Path, to: &Path) -> io::Result<()> {
    let a = handle.metadata()?;
    let b = from.symlink_metadata()?;
    if (a.dev(), a.ino()) != (b.dev(), b.ino()) || (!a.is_dir() && a.nlink() != 1) {
        return Err(deny("replaced before move"));
    }
    let source = pin(parent(from)?)?;
    let target = pin(parent(to)?)?;
    renameat_with(
        &source,
        from.file_name().ok_or_else(|| deny("source"))?,
        &target,
        to.file_name().ok_or_else(|| deny("target"))?,
        RenameFlags::NOREPLACE,
    )?;
    target.sync_all()?;
    source.sync_all()
}
pub fn dispose(file: File, path: &Path) -> io::Result<()> {
    let m = path.symlink_metadata()?;
    if (m.dev(), m.ino(), m.nlink()) != (file.metadata()?.dev(), file.metadata()?.ino(), 1) {
        return Err(deny("replaced"));
    }
    std::fs::remove_file(path)
}
pub fn empty(_file: &File, path: &Path) -> io::Result<bool> {
    Ok(std::fs::read_dir(path)?.next().is_none())
}
