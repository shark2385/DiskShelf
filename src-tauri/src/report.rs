//! Stream one snapshot into a sibling temporary file. A destination created
//! during export must win the race; no report ever overwrites an existing file.
use crate::{check_local, engine, lock, Result, Service};
use std::{
    io::{self, BufWriter, Write},
    path::Path,
};
use tempfile::NamedTempFile;

fn quoted(input: &str) -> String {
    let trimmed = input.trim_start();
    let guard =
        if trimmed.starts_with(['=', '+', '-', '@']) || input.starts_with(['\t', '\r', '\n']) {
            "'"
        } else {
            ""
        };
    format!("\"{guard}{}\"", input.replace('"', "\"\""))
}
fn write_error(_: io::Error) -> String {
    "Could not write report".into()
}

impl Service {
    pub fn save_card(&self, png: &[u8], file: &Path) -> Result<()> {
        if png.len() > 2 * 1024 * 1024
            || !png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\xc0\0\0\x02\x1c")
            || !png.ends_with(b"IEND\xaeB\x60\x82")
            || !file
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("png"))
            || file
                .file_name()
                .is_none_or(|v| v.to_string_lossy().contains(':'))
        {
            return Err("Invalid weather card or extension".into());
        }
        let parent = file.parent().ok_or("Choose a folder")?;
        check_local(parent, true)?;
        if file.symlink_metadata().is_ok()
            || ds_safety::operations::has_vault(file)
            || self.guards()?.iter().any(|p| file.starts_with(p))
        {
            return Err("Choose a new, unprotected file".into());
        }
        let mut tmp = NamedTempFile::new_in(parent).map_err(write_error)?;
        tmp.write_all(png).map_err(write_error)?;
        tmp.as_file().sync_all().map_err(write_error)?;
        check_local(parent, true)?;
        tmp.persist_noclobber(file)
            .map_err(|_| "Choose a new destination")?;
        Ok(())
    }
    /// Only the native save dialog supplies the destination.
    pub fn export_to(&self, root: &str, format: &str, file: &Path) -> Result<()> {
        self.authorized(root)?;
        if !matches!(format, "csv" | "json")
            || !file
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case(format))
            || file
                .file_name()
                .is_none_or(|name| name.to_string_lossy().contains(':'))
        {
            return Err("Use the selected report extension".into());
        }
        let parent = file.parent().ok_or("Choose a folder")?;
        check_local(parent, true)?;
        if file.symlink_metadata().is_ok() {
            return Err("Choose a new file name. DiskShelf never replaces reports.".into());
        }
        let _export = self
            .export
            .try_lock()
            .map_err(|_| "A report is already being written")?;
        if lock(&self.job)?.active() {
            return Err("Wait for the current task before exporting".into());
        }
        if self.history(root)?.is_empty() {
            return Err("Scan this folder first".into());
        }
        self.store.log(root, "export", "running")?;
        let result = self.write_report(root, format, file, parent);
        self.store.log(
            root,
            "export",
            if result.is_ok() { "done" } else { "failed" },
        )?;
        result
    }
    fn write_report(&self, root: &str, format: &str, file: &Path, parent: &Path) -> Result<()> {
        let mut tmp = NamedTempFile::new_in(parent).map_err(write_error)?;
        {
            let mut out = BufWriter::new(tmp.as_file_mut());
            let mut first = true;
            let json = format == "json";
            if json {
                out.write_all(b"[").map_err(write_error)?;
            } else {
                out.write_all(b"\xEF\xBB\xBFpath,name,kind,directory,bytes,allocated,modified_unix,created_unix,files,dirs\r\n").map_err(write_error)?;
            }
            engine::visit(&self.index, Path::new(root), |e| {
                if json {
                    if !first {
                        out.write_all(b",").map_err(write_error)?;
                    }
                    serde_json::to_writer(&mut out, &e).map_err(|_| "Invalid JSON entry")?;
                    first = false;
                } else {
                    write!(
                        out,
                        "{},{},{},{},{},{},{},{},{},{}\r\n",
                        quoted(&e.path),
                        quoted(&e.name),
                        quoted(&e.kind),
                        e.dir,
                        e.bytes,
                        e.allocated.map(|n| n.to_string()).unwrap_or_default(),
                        e.modified,
                        e.created,
                        e.files,
                        e.dirs
                    )
                    .map_err(write_error)?;
                }
                Ok(())
            })?;
            if json {
                out.write_all(b"]\n").map_err(write_error)?;
            }
            out.flush().map_err(write_error)?;
        }
        tmp.as_file().sync_all().map_err(write_error)?;
        check_local(parent, true)?;
        tmp.persist_noclobber(file)
            .map_err(|_| "Could not create a new report at this location")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spreadsheet_formulas_and_quotes_are_escaped() {
        assert_eq!(quoted(" =1,2"), "\"' =1,2\"");
        assert_eq!(quoted("a\"b"), "\"a\"\"b\"");
        assert_eq!(quoted("中文"), "\"中文\"");
    }
}
