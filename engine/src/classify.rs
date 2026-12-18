//! Extension hints for a metadata-only scan. Signatures take precedence where
//! known, except for shared containers (ZIP, ISO-BMFF, RIFF, OLE).
use std::path::Path;

pub fn kind(path: &Path, head: &[u8]) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let guess = match ext.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "avif" | "bmp" | "raw" | "tif"
        | "tiff" | "svg" | "ico" | "dng" | "cr2" | "nef" => "image",
        "mp4" | "mov" | "webm" | "m4v" | "avi" | "mkv" | "wmv" | "flv" | "mpg" | "mpeg" | "mts" => {
            "video"
        }
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "opus" | "wma" | "aiff" | "mid" => "audio",
        "txt" | "doc" | "docx" | "odt" | "rtf" | "md" | "pages" | "log" | "docm" => "document",
        "pdf" => "pdf",
        "xls" | "xlsx" | "csv" | "tsv" | "ods" | "numbers" | "xlsm" => "sheet",
        "ppt" | "pptx" | "odp" | "key" => "slides",
        "zip" | "7z" | "rar" | "bz2" | "tar" | "gz" | "xz" | "iso" | "cab" | "zst" | "tgz" => {
            "archive"
        }
        "msi" | "msix" | "appx" | "apk" | "deb" | "dmg" | "msixbundle" => "installer",
        "exe" | "dll" | "com" | "sys" | "scr" | "bin" => "executable",
        "otf" | "ttf" | "woff" | "woff2" | "ttc" => "font",
        "rs" | "py" | "java" | "kt" | "js" | "mjs" | "jsx" | "ts" | "tsx" | "cs" | "cpp" | "cc"
        | "h" | "c" | "go" | "html" | "css" | "json" | "toml" | "xml" | "sql" | "ps1" | "sh"
        | "rb" | "php" | "bat" | "swift" | "vue" | "yaml" | "yml" => "code",
        "epub" | "mobi" | "azw" | "azw3" | "cbz" | "cbr" => "book",
        "psd" | "ai" | "sketch" | "fig" | "xd" | "blend" | "indd" | "afdesign" | "dwg" => "design",
        _ => "other",
    };
    match head {
        [b'%', b'P', b'D', b'F', b'-', ..] if guess != "design" => "pdf",
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..]
        | [0xff, 0xd8, 0xff, ..]
        | [b'G', b'I', b'F', b'8', ..] => "image",
        [b'M', b'Z', ..] | [0x7f, b'E', b'L', b'F', ..] => "executable",
        [b'I', b'D', b'3', ..] | [b'f', b'L', b'a', b'C', ..] => "audio",
        [b'8', b'B', b'P', b'S', ..] | [b'B', b'L', b'E', b'N', b'D', b'E', b'R', ..] => "design",
        [b'w', b'O', b'F', b'F' | b'2', ..] | [b'O', b'T', b'T', b'O', ..] => "font",
        [b'P', b'K', 3, 4, ..]
            if !matches!(
                guess,
                "document" | "sheet" | "slides" | "book" | "installer" | "design"
            ) =>
        {
            "archive"
        }
        [0x1f, 0x8b, ..]
        | [b'R', b'a', b'r', b'!', ..]
        | [b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c, ..] => "archive",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] if !matches!(guess, "image" | "audio") => "video",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => "audio",
        _ => guess,
    }
}
