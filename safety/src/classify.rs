use super::Check;
use std::{
    fs::{File, Metadata},
    io::Read,
    path::Path,
};

fn category(ext: &str, mut file: &File) -> Check<&'static str> {
    let mut bytes = [0; 64];
    let n = file.read(&mut bytes).map_err(|_| "unavailable")?;
    let b = &bytes[..n];
    Ok(match b {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..]
        | [0xff, 0xd8, 0xff, ..]
        | [b'G', b'I', b'F', b'8', ..] => "Images",
        [b'M', b'Z', ..] => "Executables",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "Images",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "Videos",
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "Videos",
        [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1, ..] if ext == "tmp" => "Documents",
        [b'%', b'P', b'D', b'F', b'-', ..] => "PDF",
        [b'I', b'D', b'3', ..] | [b'f', b'L', b'a', b'C', ..] => "Audio",
        [b'P', b'K', 3, 4, ..]
            if !matches!(
                ext,
                "docx" | "xlsx" | "pptx" | "epub" | "odt" | "ods" | "odp"
            ) =>
        {
            "Archives"
        }
        _ => match ext {
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "heic" | "tiff" | "avif" => {
                "Images"
            }
            "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" | "wmv" => "Videos",
            "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "opus" => "Audio",
            "docx" | "doc" | "txt" | "rtf" | "md" | "odt" => "Documents",
            "pdf" => "PDF",
            "csv" | "xls" | "xlsx" | "ods" => "Spreadsheets",
            "ppt" | "pptx" | "odp" => "Presentations",
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" => "Archives",
            "msi" | "msix" | "appx" | "msixbundle" => "Installers",
            "exe" | "bat" | "com" | "cmd" => "Executables",
            "otf" | "ttf" | "woff" | "woff2" => "Fonts",
            "rs" | "py" | "js" | "tsx" | "css" | "ts" | "html" | "java" | "c" | "cpp" | "go"
            | "h" | "json" => "Code",
            "epub" | "mobi" | "azw" | "azw3" => "Books",
            "fig" | "psd" | "ai" | "sketch" | "blend" | "indd" => "Design",
            _ => "Other",
        },
    })
}

pub(super) fn bucket(group: &str, path: &Path, file: &File, meta: &Metadata) -> Check<String> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    Ok(match group {
        "type" => category(&extension, file)?.into(),
        "extension" if !extension.is_empty() => extension,
        "extension" => "Other".into(),
        "year" | "month" => {
            let seconds = meta
                .modified()
                .map_err(|_| "unavailable")?
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| "unavailable")?
                .as_secs();
            let date = time::OffsetDateTime::from_unix_timestamp(seconds as i64)
                .map_err(|_| "unavailable")?;
            if group == "month" {
                format!("{:04}-{:02}", date.year(), date.month() as u8)
            } else {
                date.year().to_string()
            }
        }
        "size" => match meta.len() {
            0..=1_048_575 => "Under 1 MiB",
            1_048_576..=104_857_599 => "1 to 100 MiB",
            104_857_600..=1_073_741_823 => "100 MiB to 1 GiB",
            _ => "1 GiB or more",
        }
        .into(),
        _ => return Err("invalid_target"),
    })
}
