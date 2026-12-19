use ds_engine::*;
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

struct Tree {
    dir: tempfile::TempDir,
    root: PathBuf,
    db: PathBuf,
}
impl Tree {
    fn new() -> Self {
        // Match the service tests: scan a plain checkout fixture instead of
        // relying on the runner's TEMP spelling or filesystem redirection.
        let dir = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let root = dir.path().join("files");
        fs::create_dir(&root).unwrap();
        let db = dir.path().join("index.db");
        Self { dir, root, db }
    }
    fn scan(&self) -> Snapshot {
        scan(&self.db, &self.root, &[], 4, &Control::default()).unwrap()
    }
    fn query(&self) -> Query {
        Query {
            root: self.root.display().to_string(),
            limit: 500,
            ..Query::default()
        }
    }
    fn item(&self, path: &str) -> Entry {
        lookup(&self.db, &self.root, &self.root.join(path))
            .unwrap()
            .unwrap()
    }
    fn write(&self, path: &str, data: impl AsRef<[u8]>) {
        let target = self.root.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, data).unwrap();
    }
    fn duplicates(&self) -> Vec<Duplicate> {
        duplicates(&self.db, &self.root, &Control::default()).unwrap()
    }
}

#[test]
fn enumerates_available_capacity() {
    let disks = volumes().unwrap();
    assert!(!disks.is_empty());
    for volume in disks {
        assert!(Path::new(&volume.root).is_absolute());
        assert!(volume.total >= volume.free);
        assert!(volume.total > 0);
    }
}

#[test]
fn cached_hierarchy_exact_lookup_and_history() {
    let t = Tree::new();
    assert!(history(&t.db, &t.root).unwrap().is_empty());
    t.write("x.txt", "abc");
    t.write("foo/foo.jpg", [0xff, 0xd8, 0xff, 0]);
    t.write("foo/bar/bar.bin", b"%PDF-1.7");
    fs::create_dir(t.root.join("empty")).unwrap();
    let old = t.scan();
    assert_eq!((old.files, old.dirs, old.bytes, old.skipped), (3, 3, 15, 0));
    assert_eq!(old.types.iter().map(|t| t.bytes).sum::<u64>(), 15);
    let foo = t.item("foo");
    assert_eq!(
        (foo.kind.as_str(), foo.files, foo.dirs, foo.bytes),
        ("folder", 2, 1, 12)
    );
    assert_eq!(t.item("foo/bar/bar.bin").kind, "pdf");
    assert_eq!(
        foo.allocated.unwrap(),
        t.item("foo/foo.jpg").allocated.unwrap() + t.item("foo/bar/bar.bin").allocated.unwrap()
    );
    let mut q = t.query();
    q.parent = Some(q.root.clone());
    q.desc = true;
    let top = query(&t.db, &q).unwrap();
    assert_eq!(top.total, 3);
    assert_eq!(top.bytes, 3);
    assert_eq!(top.map_bytes, 15);
    assert_eq!(top.items[0].name, "foo");
    q.kind = "empty".into();
    assert_eq!(query(&t.db, &q).unwrap().items[0].name, "empty");
    fs::remove_file(t.root.join("x.txt")).unwrap();
    let new = t.scan();
    assert_eq!(new.bytes, 12);
    assert!(lookup(&t.db, &t.root, &t.root.join("x.txt"))
        .unwrap()
        .is_none());
    assert_eq!(history(&t.db, &t.root).unwrap(), vec![new, old]);
}

#[test]
fn literal_search_pagination_and_export_visitor() {
    let t = Tree::new();
    t.write("Été 10%.JPG", "12");
    t.write("Été 100.JPG", "123");
    t.write("笔记/设计.rs", "456");
    t.write("item.exe", b"%PDF-1.6");
    t.write("item.pdf", b"MZabcdef");
    t.write("item.docx", b"PK\x03\x04");
    t.scan();
    assert_eq!(t.item("item.exe").kind, "pdf");
    assert_eq!(t.item("item.pdf").kind, "executable");
    assert_eq!(t.item("item.docx").kind, "document");
    let mut q = t.query();
    q.search = "été".to_string();
    q.kind = "image".into();
    q.limit = 1;
    q.desc = true;
    let page = query(&t.db, &q).unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(page.bytes, 5);
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].bytes, 3);
    q.offset = 1;
    assert_eq!(query(&t.db, &q).unwrap().items[0].bytes, 2);
    q.offset = 0;
    q.min = 3;
    assert_eq!(query(&t.db, &q).unwrap().total, 1);
    q.search = "%".into();
    q.min = 0;
    assert_eq!(query(&t.db, &q).unwrap().total, 1);
    q.search = "' OR 1=1 ;--".into();
    q.sort = "); drop table entries".into();
    assert_eq!(query(&t.db, &q).unwrap().total, 0);
    let mut q = t.query();
    q.prefix = Some(t.root.join("笔记").display().to_string());
    q.kind = "file".into();
    q.max = Some(3);
    assert_eq!(query(&t.db, &q).unwrap().items[0].kind, "code");
    q.before = Some(1);
    assert_eq!(query(&t.db, &q).unwrap().total, 0);
    let mut paths = vec![];
    visit(&t.db, &t.root, |entry| {
        paths.push(entry.path);
        Ok(())
    })
    .unwrap();
    assert_eq!(paths.len(), 7);
    assert!(paths.windows(2).all(|v| v[0] < v[1]));
    assert_eq!(
        visit(&t.db, &t.root, |_| Err("cancel".into())),
        Err("cancel".into())
    );
}

#[test]
fn hard_links_are_one_object_and_not_reclaimable() {
    let t = Tree::new();
    t.write("original.dat", "disk");
    fs::hard_link(t.root.join("original.dat"), t.root.join("alias.dat")).unwrap();
    t.write("regular.dat", "disk");
    let snapshot = t.scan();
    assert_eq!(
        (snapshot.bytes, snapshot.files, snapshot.skipped),
        (8, 2, 1)
    );
    assert!(t.duplicates().is_empty());
}

#[test]
fn rejects_sample_collisions_and_replaced_paths() {
    let t = Tree::new();
    t.write("A", "abc");
    t.write("B", "abc");
    t.write("other", "xyz");
    let mut a = vec![0; 512 * 1024];
    t.write("p/cover.dat", &a);
    a[11111] = 1;
    t.write("q/cover.dat", &a);
    t.scan();
    let groups = t.duplicates();
    assert_eq!(groups.len(), 1);
    assert_eq!(
        groups[0].hash,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(groups[0].items.len(), 2);
    assert_eq!(groups[0].savings, groups[0].items[1].allocated.unwrap());
    fs::rename(t.root.join("B"), t.root.join("gone")).unwrap();
    t.write("B", "abc");
    assert!(
        t.duplicates().is_empty(),
        "replacement must not be approved from stale index"
    );
    t.scan();
    assert_eq!(t.duplicates()[0].items.len(), 3);
    t.write("q/cover.dat", vec![0; 512 * 1024]);
    t.scan();
    assert_eq!(t.duplicates().len(), 2);
}

#[test]
fn control_cancellation_never_publishes_a_partial_snapshot() {
    let t = Tree::new();
    t.write("keep", "ok");
    let initial = t.scan();
    t.write("next", "pending");
    let control = Control::default();
    control.pause(true);
    thread::scope(|s| {
        let task = s.spawn(|| scan(&t.db, &t.root, &[], 1, &control));
        thread::sleep(Duration::from_millis(50));
        assert!(!task.is_finished());
        assert_eq!(control.progress(), Progress::default());
        control.cancel();
        assert!(task.join().unwrap().is_err());
    });
    assert!(duplicates(&t.db, &t.root, &control).is_err());
    assert_eq!(history(&t.db, &t.root).unwrap(), vec![initial]);
    assert!(lookup(&t.db, &t.root, &t.root.join("next"))
        .unwrap()
        .is_none());
    let control = Control::default();
    control.pause(true);
    thread::scope(|s| {
        let task = s.spawn(|| scan(&t.db, &t.root, &[], 2, &control));
        control.pause(false);
        assert_eq!(task.join().unwrap().unwrap().files, 2);
    });
}

#[test]
fn excludes_private_files_does_not_confuse_skipped_with_empty() {
    let t = Tree::new();
    t.write("nested/excluded/file", "no");
    t.write("nested2/file", "allowed");
    let ignored = t.root.join("nested/excluded");
    let snap = scan(
        &t.db,
        &t.root,
        std::slice::from_ref(&ignored),
        1,
        &Control::default(),
    )
    .unwrap();
    assert_eq!((snap.files, snap.skipped), (1, 1));
    let mut q = t.query();
    q.kind = "empty".into();
    assert_eq!(query(&t.db, &q).unwrap().total, 0);
    assert!(scan(
        &t.db,
        &ignored,
        std::slice::from_ref(&t.root),
        1,
        &Control::default()
    )
    .is_err());
    assert!(scan(&t.db, &ignored.join("../.."), &[], 1, &Control::default()).is_err());
}

#[test]
fn roots_are_isolated_and_scanner_skips_its_database() {
    let t = Tree::new();
    let db = t.root.join("self.db");
    t.write("one", "first");
    let snap = scan(&db, &t.root, &[], 1, &Control::default()).unwrap();
    assert_eq!((snap.files, snap.bytes), (1, 5));
    let different = t.dir.path().join("other");
    fs::create_dir(&different).unwrap();
    fs::write(different.join("two"), b"ok").unwrap();
    scan(&db, &different, &[], 1, &Control::default()).unwrap();
    assert!(lookup(&db, &different, &t.root.join("one"))
        .unwrap()
        .is_none());
    assert_eq!(history(&db, &t.root).unwrap()[0].bytes, 5);
}

#[test]
fn bounded_directory_queue_has_no_starvation() {
    let t = Tree::new();
    for n in 0..260 {
        t.write(&format!("d{n}/file"), "test");
    }
    let result = scan(&t.db, &t.root, &[], 1, &Control::default()).unwrap();
    assert_eq!((result.dirs, result.files, result.bytes), (260, 260, 1040));
}

#[cfg(unix)]
#[test]
fn sparse_files_and_symlink_cycles() {
    use std::os::unix::{fs::symlink, fs::MetadataExt};
    let t = Tree::new();
    let big = t.root.join("huge");
    fs::File::create(&big).unwrap().set_len(1 << 30).unwrap();
    symlink(&t.root, t.root.join("loop")).unwrap();
    symlink(&big, t.root.join("alias")).unwrap();
    let result = t.scan();
    assert_eq!(result.files, 1);
    assert_eq!(result.skipped, 2);
    assert_eq!(result.bytes, 1 << 30);
    assert_eq!(
        result.allocated,
        Some(big.metadata().unwrap().blocks() * 512)
    );
    assert!(scan(&t.db, &t.root.join("loop"), &[], 1, &Control::default()).is_err());
}

#[cfg(unix)]
#[test]
fn unreadable_directory_gets_skipped() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tree::new();
    t.write("restricted/x", "restricted");
    t.write("visible", "ok");
    let denied = t.root.join("restricted");
    fs::set_permissions(&denied, fs::Permissions::from_mode(0o000)).unwrap();
    let restricted = fs::read_dir(&denied).is_err();
    let result = t.scan();
    fs::set_permissions(&denied, fs::Permissions::from_mode(0o700)).unwrap();
    if restricted {
        assert_eq!((result.files, result.skipped), (1, 1));
    } else {
        assert_eq!(result.files, 2, "Privileged processes can read mode 000");
    }
}

#[cfg(windows)]
#[test]
fn windows_junction_cannot_escape_or_loop() {
    let t = Tree::new();
    t.write("inside", "ok");
    let target = t.dir.path().join("outside");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("secret"), b"outside").unwrap();
    let status = std::process::Command::new("cmd.exe")
        .current_dir(&t.root)
        .args(["/D", "/C", "mklink", "/J", "link", r"..\outside"])
        .status()
        .unwrap();
    assert!(status.success());
    let result = t.scan();
    assert_eq!((result.files, result.skipped), (1, 1));
    assert!(scan(&t.db, &t.root.join("link"), &[], 1, &Control::default()).is_err());
    fs::remove_dir(t.root.join("link")).unwrap();
    assert!(target.join("secret").is_file());
}

#[test]
fn extension_filter_is_exact_and_case_insensitive() {
    let t = Tree::new();
    t.write("docs/name.PdF", b"abc");
    t.write("docs/name.pdf.bak", b"abc");
    t.scan();
    let mut q = t.query();
    q.extension = Some("pdf".into());
    let p = query(&t.db, &q).unwrap();
    assert_eq!(p.total, 1);
    assert_eq!(p.bytes, 3);
    assert_eq!(p.items[0].name, "name.PdF");
}

#[test]
fn unicode_long_paths_large_files_and_read_only_integrity() {
    let t = Tree::new();
    let mut folder = t.root.join("用户 空间");
    for _ in 0..20 {
        folder.push("扫描验证-0123456789");
    }
    fs::create_dir_all(&folder).unwrap();
    let hidden = folder.join(".隐藏 文档.数据");
    fs::write(&hidden, "完整性检查").unwrap();
    let copy = t.root.join("副本.txt");
    fs::copy(&hidden, &copy).unwrap();
    let before = fs::metadata(&hidden).unwrap().modified().unwrap();
    let large = t.root.join("超大文件.bin");
    fs::File::create(&large)
        .unwrap()
        .set_len(101_000_000)
        .unwrap();
    let snapshot = t.scan();
    assert_eq!(snapshot.files, 3);
    assert_eq!(snapshot.skipped, 0);
    let mut q = t.query();
    q.min = 100_000_000;
    q.kind = "file".into();
    let result = query(&t.db, &q).unwrap();
    assert_eq!(result.total, 1);
    assert_eq!(result.items[0].name, "超大文件.bin");
    let groups = t.duplicates();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].items.len(), 2);
    assert_eq!(fs::read_to_string(&hidden).unwrap(), "完整性检查");
    assert_eq!(fs::read(&hidden).unwrap(), fs::read(copy).unwrap());
    assert_eq!(fs::metadata(&hidden).unwrap().modified().unwrap(), before);
    assert_eq!(fs::metadata(large).unwrap().len(), 101_000_000);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn map_total_is_independent_of_pagination_and_nesting() {
    let t = Tree::new();
    t.write("目录/深层/说明.txt", "123456");
    t.write("目录/文件", "abc");
    t.scan();
    let mut q = t.query();
    q.limit = 1;
    q.parent = Some(t.item("目录").path);
    let page = query(&t.db, &q).unwrap();
    assert_eq!((page.total, page.map_bytes, page.bytes), (2, 9, 3));
    q.parent = None;
    assert_eq!(query(&t.db, &q).unwrap().map_bytes, 9);
}

#[cfg(windows)]
#[test]
fn hidden_file_is_indexed_and_exclusive_file_is_skipped() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN;
    let t = Tree::new();
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(FILE_ATTRIBUTE_HIDDEN)
        .open(t.root.join("隐藏.txt"))
        .unwrap();
    t.write("locked", "unavailable");
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(t.root.join("locked"))
        .unwrap();
    let s = t.scan();
    assert_eq!((s.files, s.skipped), (1, 1));
    assert_eq!(t.item("隐藏.txt").name, "隐藏.txt");
    drop(handle);
    assert_eq!(t.scan().files, 2);
}

#[test]
fn paginated_comparisons_pin_a_reference_and_expire_on_rescan() {
    let t = Tree::new();
    for i in 0..22 {
        t.write(&format!("many/{i:03}.bin"), "same");
    }
    for group in 0..9 {
        for n in 0..2 {
            t.write(&format!("pair/{group}-{n}.bin"), format!("pair-{group}"));
        }
    }
    t.scan();
    let index = duplicate_index(&t.db, &t.root, &Control::default()).unwrap();
    let first = index.page(0, "copies", None).unwrap();
    assert_eq!((first.total, first.copies, first.items.len()), (10, 30, 6));
    let next = index.page(6, "copies", None).unwrap();
    assert_eq!(next.items.len(), 4);
    let group = &first.items[0];
    assert_eq!((group.count, group.items.len()), (22, 11));
    let keep = &group.items[0].path;
    let mut seen = std::collections::BTreeSet::new();
    for offset in [0, 10, 20] {
        let p = index.page(offset, "copies", Some(&group.hash)).unwrap();
        assert_eq!(keep, &p.items[0].items[0].path);
        for file in p.items[0].items.iter().skip(1) {
            assert_eq!(index.pair(&file.path, keep).unwrap(), group.hash);
            assert!(seen.insert(file.path.clone()));
        }
    }
    assert_eq!(seen.len(), 21);
    assert!(index.pair(keep, keep).is_err());
    assert!(index.pair(&next.items[0].items[0].path, keep).is_err());
    assert!(index.page(0, "unknown", None).is_err());
    let mut counts = (0, 0);
    index
        .visit(|_, pinned, _| {
            if pinned {
                counts.0 += 1;
            } else {
                counts.1 += 1;
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(counts, (10, 30));
    t.scan();
    assert!(index.page(0, "copies", None).is_err());
}

#[test]
fn snapshots_save_exact_top_directory_sizes_and_filter_empty_rows_once() {
    let t = Tree::new();
    for i in 0..36 {
        t.write(&format!("dir{i}/file"), vec![b'a'; i + 1]);
    }
    for i in 0..12 {
        fs::create_dir(t.root.join(format!("empty{i:02}"))).unwrap();
    }
    let first = t.scan();
    assert_eq!(first.directory_count, Some(48));
    assert_eq!(first.directories.len(), 32);
    assert_eq!(first.directories[0].bytes, 36);
    let mut q = t.query();
    q.kind = "empty".into();
    q.offset = 3;
    q.limit = 2;
    let mut inspected = 0;
    let result = empty_query(&t.db, &q, |entry| {
        inspected += 1;
        entry.name != "empty00"
    })
    .unwrap();
    assert_eq!((result.total, inspected, result.items.len()), (11, 12, 2));
    t.write("dir35/two", "abc");
    let next = t.scan();
    assert_eq!(next.directories[0].bytes, 39);
    assert_eq!(history(&t.db, &t.root).unwrap(), vec![next, first]);
}

#[test]
#[ignore = "20,002 real files; run explicitly for release stress tests"]
fn large_duplicate_group_crosses_the_old_limit() {
    let t = Tree::new();
    for i in 0..20_002 {
        t.write(&format!("batch-{}/{i:05}.dat", i / 500), b"one");
    }
    t.scan();
    let index = duplicate_index(&t.db, &t.root, &Control::default()).unwrap();
    let first = index.page(0, "savings", None).unwrap();
    assert_eq!((first.total, first.copies), (1, 20_001));
    let last = index
        .page(20_000, "savings", Some(&first.items[0].hash))
        .unwrap();
    assert_eq!(last.items[0].items.len(), 2);
    assert_eq!(last.items[0].items[0], first.items[0].items[0]);
}
