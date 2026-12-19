//! Use the current user's Shell namespace. Never construct paths in $Recycle.Bin,
//! parse private Windows metadata or accept a path, PIDL or verb over IPC.
use super::{approve, approved, shell, work, Desktop};
use diskshelf::Result;
use serde::Serialize;
use std::{
    hash::{BuildHasher, Hash, Hasher, RandomState},
    path::{Path, PathBuf},
    ptr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::State;
use windows::{
    core::{s, w, Interface, GUID, PCWSTR, PWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::{
            Shell::{
                BHID_EnumItems, BHID_SFUIObject, IContextMenu, IEnumShellItems, IShellItem,
                IShellItem2, SHCreateItemFromParsingName, SHEmptyRecycleBinW, CMF_NORMAL,
                CMINVOKECOMMANDINFO, SEE_MASK_NOASYNC, SIGDN_NORMALDISPLAY,
            },
            WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, SW_SHOWNORMAL},
        },
    },
};
use windows_sys::Win32::UI::Shell::{ILGetSize, SHGetIDListFromObject};

const PAGE: usize = 25;
// FMTID_Displaced with PID_DISPLACED_FROM and PID_DISPLACED_DATE (shlguid.h).
const FROM: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871),
    pid: 2,
};
const WHEN: PROPERTYKEY = PROPERTYKEY {
    fmtid: FROM.fmtid,
    pid: 3,
};
// PKEY_FileName and PKEY_Size from propkey.h.
const NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x41cf5ae0_f75a_4806_bd87_59c7d9248eb9),
    pid: 100,
};
const SIZE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac),
    pid: 12,
};

#[derive(Serialize)]
pub(super) struct Recycled {
    name: String,
    from: Option<String>,
    bytes: Option<u64>,
    deleted: Option<u64>,
    token: Option<u64>,
}
#[derive(Serialize)]
pub(super) struct RecyclePage {
    items: Vec<Recycled>,
    more: bool,
    enabled: bool,
}
struct Ticket {
    token: u64,
    at: Instant,
    pidl: Vec<u8>,
    original: PathBuf,
    ticks: u64,
    bytes: Option<u64>,
}
static IDS: AtomicU64 = AtomicU64::new(1);
static CURRENT_PAGE: Mutex<Vec<Ticket>> = Mutex::new(Vec::new());

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: created only after successful initialization on this thread.
        unsafe { CoUninitialize() }
    }
}
async fn on_shell<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    work(move || {
        // Dedicated STA. No Shell interfaces or allocated strings cross threads.
        std::thread::Builder::new()
            .name("diskshelf-recycle".into())
            .spawn(move || {
                // SAFETY: this new thread has no existing COM apartment.
                unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
                    .ok()
                    .map_err(|_| "shell")?;
                let _apartment = Apartment;
                f()
            })
            .map_err(|_| "shell")?
            .join()
            .map_err(|_| "shell")?
    })
    .await
}
fn enumeration() -> Result<IEnumShellItems> {
    // SAFETY: only the built-in CLSID_RecycleBin, never the user's input.
    unsafe {
        let bin: IShellItem =
            SHCreateItemFromParsingName(w!("::{645FF040-5081-101B-9F08-00AA002F954E}"), None)
                .map_err(|_| "shell")?;
        bin.BindToHandler(None, &BHID_EnumItems)
            .map_err(|_| "shell".into())
    }
}
fn next(list: &IEnumShellItems) -> Result<Option<IShellItem>> {
    let mut one = [None];
    // SAFETY: Next may omit pceltFetched for a single requested item.
    unsafe { list.Next(&mut one, None) }.map_err(|_| "shell")?;
    Ok(one[0].take())
}
fn owned(text: windows::core::Result<PWSTR>) -> Option<String> {
    let wide = text.ok()?;
    if wide.is_null() {
        return None;
    }
    // SAFETY: GetDisplayName / GetString return a task-allocated wide string.
    unsafe {
        let copy = wide.to_string().ok();
        CoTaskMemFree(Some(wide.0.cast()));
        copy.filter(|s| !s.is_empty())
    }
}
fn identity(item: &IShellItem) -> Result<Vec<u8>> {
    // SAFETY: copy the complete Shell-issued identifier before freeing it.
    // This buffer is only compared for equality, never passed back to COM.
    unsafe {
        let mut id = ptr::null_mut();
        if SHGetIDListFromObject(item.as_raw(), &mut id) < 0 || id.is_null() {
            return Err("shell".into());
        }
        let size = ILGetSize(id) as usize;
        let bytes = (2..=131072)
            .contains(&size)
            .then(|| std::slice::from_raw_parts(id.cast::<u8>(), size).to_vec());
        CoTaskMemFree(Some(id.cast()));
        bytes.ok_or("shell".into())
    }
}
fn original(from: &str, name: &str) -> Option<PathBuf> {
    // No hidden extension guesses, drive-relative paths, control characters,
    // alternate streams, device aliases or Shell-generated physical names.
    let dir = Path::new(from);
    if !dir.is_absolute()
        || name.is_empty()
        || name.contains(['\\', '/', ':'])
        || name.ends_with([' ', '.'])
        || name.to_ascii_uppercase().starts_with("$R")
        || from
            .chars()
            .chain(name.chars())
            .any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return None;
    }
    Some(dir.join(name))
}
fn describe(item: &IShellItem) -> Result<(Recycled, Option<Ticket>)> {
    let details = item.cast::<IShellItem2>().ok();
    // SAFETY: all property keys are fixed and all COM objects are on this STA.
    let (display, from, name, bytes, ticks) = unsafe {
        let get = |key: &PROPERTYKEY| owned(details.as_ref()?.GetString(key));
        let ticks = details
            .as_ref()
            .and_then(|d| d.GetFileTime(&WHEN).ok())
            .map(|t| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime))
            .filter(|t| *t >= 116444736000000000);
        (
            owned(item.GetDisplayName(SIGDN_NORMALDISPLAY)),
            get(&FROM),
            get(&NAME),
            details.as_ref().and_then(|d| d.GetUInt64(&SIZE).ok()),
            ticks,
        )
    };
    let ticket = (|| {
        let original = original(from.as_deref()?, name.as_deref()?)?;
        Some(Ticket {
            token: IDS.fetch_add(1, Ordering::Relaxed),
            at: Instant::now(),
            pidl: identity(item).ok()?,
            original,
            ticks: ticks?,
            bytes,
        })
    })();
    let record = Recycled {
        name: if ticket.is_some() {
            name
        } else {
            display.or(name)
        }
        .ok_or("shell")?,
        from,
        bytes,
        deleted: ticks.map(|t| t / 10_000_000 - 11_644_473_600),
        token: ticket.as_ref().map(|t| t.token),
    };
    Ok((record, ticket))
}
#[tauri::command]
pub(super) async fn recycle_page(offset: u32) -> Result<RecyclePage> {
    on_shell(move || {
        let list = enumeration()?;
        if offset != 0 {
            // SAFETY: skips items in this local enumerator only.
            unsafe { list.Skip(offset) }.map_err(|_| "shell")?;
        }
        let enabled = approved("recycle");
        let mut items = Vec::new();
        let mut tickets = Vec::new();
        while items.len() < PAGE {
            let Some(item) = next(&list)? else { break };
            let (mut record, ticket) = describe(&item)?;
            if enabled {
                tickets.extend(ticket);
            } else {
                record.token = None;
            }
            items.push(record);
        }
        let more = next(&list)?.is_some();
        *CURRENT_PAGE.lock().map_err(|_| "shell")? = tickets;
        Ok(RecyclePage {
            items,
            more,
            enabled,
        })
    })
    .await
}

fn find_ticket(expected: &Ticket) -> Result<IShellItem> {
    let list = enumeration()?;
    while let Some(item) = next(&list)? {
        if identity(&item)? != expected.pidl {
            continue;
        }
        let (_, Some(current)) = describe(&item)? else {
            break;
        };
        if current.original == expected.original
            && current.ticks == expected.ticks
            && current.bytes == expected.bytes
        {
            return Ok(item);
        }
        break;
    }
    Err("stale".into())
}
fn restore(ticket: Ticket, protected: &[PathBuf]) -> Result<()> {
    if ticket.at.elapsed() > Duration::from_secs(300) {
        return Err("stale".into());
    }
    let original = &ticket.original;
    let check =
        || ds_safety::operations::pin_restore_parent(original, protected).map_err(|_| "conflict");
    let _pinned = check()?;
    if !approve(format!(
        "还原此回收站项目到原位置？\nRestore this item to its original location?\n\n{}",
        original.display()
    )) {
        return Err("cancel".into());
    }
    let item = find_ticket(&ticket)?;
    // SAFETY: fixed canonical Recycle Bin verb on the re-enumerated item.
    // No silent UI, overwrite, default action, executable or arbitrary verb.
    unsafe {
        let menu: IContextMenu = item
            .BindToHandler(None, &BHID_SFUIObject)
            .map_err(|_| "shell")?;
        let popup = CreatePopupMenu().map_err(|_| "shell")?;
        let hr = menu.QueryContextMenu(popup, 0, 1, 0x7fff, CMF_NORMAL);
        let _ = DestroyMenu(popup);
        hr.ok().map_err(|_| "shell")?;
        let _rechecked = check()?;
        menu.InvokeCommand(&CMINVOKECOMMANDINFO {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
            fMask: SEE_MASK_NOASYNC,
            lpVerb: s!("undelete"),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        })
        .map_err(|_| "unconfirmed")?;
    }
    if !original.try_exists().unwrap_or(false)
        || !matches!(find_ticket(&ticket),Err(ref e) if e=="stale")
    {
        return Err("unconfirmed".into());
    }
    Ok(())
}
#[tauri::command]
pub(super) async fn restore_recycled(state: State<'_, Desktop>, token: u64) -> Result<()> {
    if !approved("recycle") {
        return Err("locked".into());
    }
    let service = state.service.clone();
    let ticket = {
        let mut entries = CURRENT_PAGE.lock().map_err(|_| "shell")?;
        let index = entries
            .iter()
            .position(|e| e.token == token)
            .ok_or("stale")?;
        entries.swap_remove(index)
    };
    on_shell(move || service.with_recycle_guard(|protected| restore(ticket, protected))).await
}

// Detect a changing bin across the native approval, including equal-size replacements.
// Stream one opaque PIDL at a time instead of retaining an unbounded item list.
fn inventory(seed: &RandomState) -> Result<([i64; 2], u64)> {
    let stats = shell::recycle_info()?;
    let mut hash = seed.build_hasher();
    let list = enumeration()?;
    let mut count = 0;
    while let Some(item) = next(&list)? {
        identity(&item)?.hash(&mut hash);
        count += 1;
    }
    if count == 0 || count != stats[0] || shell::recycle_info()? != stats {
        return Err("stale".into());
    }
    Ok((stats, hash.finish()))
}
#[tauri::command]
pub(super) async fn empty_recycle(
    state: State<'_, Desktop>,
    phrase: String,
    count: i64,
    bytes: i64,
) -> Result<()> {
    if !approved("recycle") || phrase != "EMPTY" {
        return Err("locked".into());
    }
    let service = state.service.clone();
    on_shell(move ||service.with_recycle_guard(|_| {
        let seed=RandomState::new();
        let before=inventory(&seed)?;
        if before.0!=[count,bytes] {return Err("stale".into());}
        if !approve(format!("永久清空所有磁盘的回收站？无法撤销。\nPermanently empty the Recycle Bin on ALL drives? This cannot be undone.\n\n{count} 项 / items · {bytes} bytes")) {
            return Err("cancel".into());
        }
        if inventory(&seed)?!=before {return Err("stale".into());}
        // SAFETY: zero flags preserve Windows' own final confirmation.
        unsafe { SHEmptyRecycleBinW(None,PCWSTR::null(),0) }.map_err(|_|"unconfirmed")?;
        if shell::recycle_info()?[0]!=0 {return Err("unconfirmed".into());}
        Ok(())
    })).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_ambiguous_recycle_names_without_touching_the_shell() {
        for name in [
            "..",
            "",
            r"..\file",
            "D:target",
            "a:b",
            "a.",
            "$Rfake",
            "file\u{202e}txt",
        ] {
            assert!(original(r"C:\Users\Jane", name).is_none());
        }
        assert!(original("C:relative", "item").is_none());
        assert_eq!(
            original(r"D:\资料", "报告.pdf"),
            Some(PathBuf::from(r"D:\资料\报告.pdf"))
        );
    }
}
