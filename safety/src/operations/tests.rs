use super::*;
use crate::tests::sandbox;

const DATA: &[u8] = b"authorized contents";

#[cfg(windows)]
pub(super) fn own_fixture(file: &Path) {
    // An elevated runner may create files owned by Administrators instead
    // of its individual account. Keep the production owner check strict;
    // assign only this test-created source to the runner's individual SID.
    if platform::check_owner(&File::open(file).unwrap()).is_err() {
        // Rust accepts either separator, but takeown expects native paths.
        let native_path = file.to_str().unwrap().replace('/', "\\");
        let output = std::process::Command::new("takeown.exe")
            .arg("/F")
            .arg(&native_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "could not take ownership of test fixture {native_path}: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        platform::check_owner(&File::open(file).unwrap()).unwrap();
    }
}

struct Lab {
    root: tempfile::TempDir,
    file: PathBuf,
    output: PathBuf,
    vault: PathBuf,
    log: File,
    cancel: AtomicBool,
}

impl Lab {
    fn new() -> Self {
        let root = sandbox();
        let file = root.path().join("sample.txt");
        let log = File::options()
            .create_new(true)
            .append(true)
            .open(root.path().join("journal"))
            .unwrap();
        fs::write(&file, DATA).unwrap();
        #[cfg(windows)]
        own_fixture(&file);
        let output = root.path().join("destination");
        let vault = root.path().join("vault");
        fs::create_dir(&vault).unwrap();
        fs::create_dir(&output).unwrap();
        fs::create_dir(output.join("Documents")).unwrap();
        Self {
            root,
            file,
            output,
            vault,
            log,
            cancel: AtomicBool::new(false),
        }
    }
    fn plan(&self) -> Pending {
        prepare(
            self.root.path(),
            &self.file,
            &[],
            Intent::Organize {
                output: &self.output,
                group: "type",
            },
            &self.cancel,
        )
        .unwrap()
    }
    fn migrate(&self) -> Pending {
        prepare(
            self.root.path(),
            &self.file,
            &[],
            Intent::Migrate {
                output: &self.output,
                vault: &self.vault,
                limit: 1024,
            },
            &self.cancel,
        )
        .unwrap()
    }
    fn execute(&mut self, p: Pending) -> io::Result<Receipt> {
        p.execute(&[], &mut self.log, &self.cancel, |_| true)
    }
}

#[test]
fn no_approval_cancel_or_new_protection_preserves_source() {
    let mut lab = Lab::new();
    assert!(lab
        .plan()
        .execute(&[], &mut lab.log, &lab.cancel, |_| false)
        .is_err());
    assert!(lab
        .plan()
        .execute(
            std::slice::from_ref(&lab.file),
            &mut lab.log,
            &lab.cancel,
            |_| true
        )
        .is_err());
    let p = lab.migrate();
    lab.cancel.store(true, Ordering::Relaxed);
    assert!(lab.execute(p).is_err());
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
    assert_eq!(lab.log.metadata().unwrap().len(), 0);
}

#[test]
fn changed_identity_or_same_length_edit_aborts() {
    let mut lab = Lab::new();
    let p = lab.plan();
    fs::rename(&lab.file, lab.root.path().join("replaced")).unwrap();
    fs::write(&lab.file, DATA).unwrap();
    assert!(lab.execute(p).is_err());
    let p = lab.plan();
    fs::write(&lab.file, vec![1u8; DATA.len()]).unwrap();
    assert!(lab.execute(p).is_err());
    assert!(lab.file.exists());
}

#[test]
fn new_target_and_new_hard_link_never_overwritten() {
    let mut lab = Lab::new();
    let p = lab.migrate();
    fs::write(lab.output.join("sample.txt"), b"other").unwrap();
    assert!(lab.execute(p).is_err());
    assert_eq!(fs::read(lab.output.join("sample.txt")).unwrap(), b"other");
    let p = lab.plan();
    fs::hard_link(&lab.file, lab.root.path().join("alias")).unwrap();
    assert!(lab.execute(p).is_err());
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
}

#[test]
fn reversible_move_skips_restore_conflict_and_can_retry() {
    let mut lab = Lab::new();
    let receipt = lab.execute(lab.plan()).unwrap();
    let at = receipt.originals().1;
    assert_eq!(fs::read(at).unwrap(), DATA);
    assert!(!lab.file.exists());
    fs::write(&lab.file, b"new file").unwrap();
    assert!(receipt
        .restore(&[], &mut lab.log, &lab.cancel, |_| true)
        .is_err());
    assert_eq!(fs::read(&lab.file).unwrap(), b"new file");
    fs::rename(&lab.file, lab.root.path().join("new.txt")).unwrap();
    receipt
        .restore(&[], &mut lab.log, &lab.cancel, |_| true)
        .unwrap();
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
    assert!(!at.exists());
}

#[test]
fn failed_journal_or_capacity_check_stops_changes() {
    let mut lab = Lab::new();
    let mut readonly = File::open(lab.root.path().join("journal")).unwrap();
    assert!(lab
        .plan()
        .execute(&[], &mut readonly, &lab.cancel, |_| true)
        .is_err());
    assert!(ensure_space(1, DATA.len() as u64).is_err());
    let p = lab.migrate();
    fs::write(lab.vault.join("existing"), [0u8; 1024]).unwrap();
    assert!(lab.execute(p).is_err());
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
}

#[test]
fn copy_rechecks_sha_before_publish_and_preserves_source_on_failure() {
    let mut lab = Lab::new();
    let p = lab.migrate();
    let mut wrong = File::open(lab.root.path().join("journal")).unwrap();
    let target = p.copy.as_deref().unwrap();
    assert!(verified_copy(
        &mut wrong,
        target,
        &p.expected,
        &mut lab.log,
        &lab.file,
        &[],
        &lab.cancel
    )
    .is_err());
    assert!(!target.exists());
    assert!(!partial_path(target, &p.expected).unwrap().exists());
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
}

#[test]
fn verified_copy_quarantine_and_restore_leave_destination_intact() {
    let mut lab = Lab::new();
    let receipt = lab.execute(lab.migrate()).unwrap();
    let dest = lab.output.join("sample.txt");
    assert_eq!(fs::read(&dest).unwrap(), DATA);
    assert_eq!(fs::read(receipt.originals().1).unwrap(), DATA);
    assert!(!lab.file.exists());
    receipt
        .restore(&[], &mut lab.log, &lab.cancel, |_| true)
        .unwrap();
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
    assert_eq!(fs::read(&dest).unwrap(), DATA);
    let journal = fs::read_to_string(lab.root.path().join("journal")).unwrap();
    assert!(journal.contains("copy-verified") && journal.contains("restored"));
}

#[test]
fn cleanup_cannot_process_personal_documents() {
    let lab = Lab::new();
    assert!(prepare(
        lab.root.path(),
        &lab.file,
        &[],
        Intent::Quarantine {
            vault: &lab.vault,
            limit: 1024
        },
        &lab.cancel
    )
    .is_err());
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
}

#[test]
fn cancellation_between_blocks_does_not_publish_partial_data() {
    struct StopAfterBlock<'a> {
        cancel: &'a AtomicBool,
        output: &'a mut File,
    }
    impl Write for StopAfterBlock<'_> {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.output.write_all(data)?;
            self.cancel.store(true, Ordering::Relaxed);
            Ok(data.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            self.output.flush()
        }
    }
    let lab = Lab::new();
    let mut partial = File::create_new(lab.output.join("partial.part")).unwrap();
    fs::write(&lab.file, vec![7u8; 150_000]).unwrap();
    let mut source = File::open(&lab.file).unwrap();
    let mut writer = StopAfterBlock {
        cancel: &lab.cancel,
        output: &mut partial,
    };
    assert!(stream_copy(&mut source, &mut writer, &lab.cancel).is_err());
    assert_eq!(partial.metadata().unwrap().len(), 64 * 1024);
    assert_eq!(fs::read(&lab.file).unwrap(), vec![7u8; 150_000]);
    assert!(!lab.output.join("sample.txt").exists());
}

#[test]
fn destination_link_substituted_after_approval_is_rejected() {
    let mut lab = Lab::new();
    let pending = lab.plan();
    let dest = lab.output.join("Documents");
    fs::rename(&dest, lab.output.join("old")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&lab.vault, &dest).unwrap();
    #[cfg(windows)]
    junction::create(&lab.vault, &dest).unwrap();
    assert!(lab.execute(pending).is_err());
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
    assert!(!lab.vault.join("sample.txt").exists());
    #[cfg(windows)]
    junction::delete(&dest).unwrap();
}

#[test]
fn changed_recovery_object_is_never_restored() {
    let mut lab = Lab::new();
    let receipt = lab.execute(lab.migrate()).unwrap();
    fs::write(receipt.originals().1, b"substitute").unwrap();
    assert!(receipt
        .restore(&[], &mut lab.log, &lab.cancel, |_| true)
        .is_err());
    assert!(!lab.file.exists());
    assert_eq!(fs::read(lab.output.join("sample.txt")).unwrap(), DATA);
}

impl Lab {
    fn migration_ticket(&self) -> Ticket {
        Ticket::prepare(
            self.root.path(),
            &self.file,
            Route::Migrate(self.output.join("sample.txt")),
            &[],
            &self.cancel,
        )
        .unwrap()
    }
    fn apply_ticket(&mut self, t: &Ticket) {
        t.apply("apply", &[], &mut self.log, &self.cancel).unwrap();
        #[cfg(windows)]
        if let Some(copy) = &t.copy {
            own_fixture(copy);
        }
    }
}

#[test]
fn migration_binds_destination_before_removing_source_and_recovers_after_restart() {
    let mut lab = Lab::new();
    let t = lab.migration_ticket();
    let pending = serde_json::to_string(&t).unwrap();
    assert!(!t.can_finalize());
    assert_eq!(t.locate(), "original");
    lab.apply_ticket(&t);
    assert_eq!(t.locate(), "held");
    assert!(t.can_finalize());
    assert!(!t.can_purge());
    assert!(t.apply("purge", &[], &mut lab.log, &lab.cancel).is_err());
    // Simulate process termination after source rename but before SQLite commit.
    let journal = File::options()
        .read(true)
        .append(true)
        .open(lab.root.path().join("journal"))
        .unwrap();
    journal.try_lock().unwrap();
    let copy = t.copy.as_ref().unwrap();
    let recovered: Ticket = serde_json::from_str(&pending).unwrap();
    assert_eq!(recovered.locate(), "unknown");
    assert_eq!(recovered.reconcile(&journal, &[]), "held");
    drop(journal);
    assert!(recovered.can_finalize());
    let stored = serde_json::to_string(&recovered).unwrap();
    let current: Ticket = serde_json::from_str(&stored).unwrap();
    assert!(current.can_finalize());
    assert!(current
        .apply(
            "finalize",
            std::slice::from_ref(copy),
            &mut lab.log,
            &lab.cancel
        )
        .is_err());
    assert!(t.held.exists());
    lab.cancel.store(true, Ordering::Release);
    assert!(current
        .apply("finalize", &[], &mut lab.log, &lab.cancel)
        .is_err());
    lab.cancel.store(false, Ordering::Release);
    assert_eq!(fs::read(&t.held).unwrap(), DATA);
    current
        .apply("finalize", &[], &mut lab.log, &lab.cancel)
        .unwrap();
    assert!(!t.held.exists());
    assert_eq!(fs::read(copy).unwrap(), DATA);
    assert!(current
        .apply("restore", &[], &mut lab.log, &lab.cancel)
        .is_err());
    let journal_text = fs::read_to_string(lab.root.path().join("journal")).unwrap();
    assert!(journal_text.contains("finalized"));
}

#[test]
fn replacement_even_identical_never_authorizes_disposal_and_restore_keeps_both() {
    let mut lab = Lab::new();
    let t = lab.migration_ticket();
    lab.apply_ticket(&t);
    let dest = t.copy.as_ref().unwrap();
    let previous = lab.output.join("moved.txt");
    fs::rename(dest, &previous).unwrap();
    assert!(t.can_rescue(&[]));
    assert!(!t.can_rescue(std::slice::from_ref(&t.held)));
    fs::write(&t.source, b"conflict").unwrap();
    assert!(!t.can_rescue(&[]));
    fs::remove_file(&t.source).unwrap();
    assert!(t.apply("finalize", &[], &mut lab.log, &lab.cancel).is_err());
    fs::write(dest, DATA).unwrap();
    #[cfg(windows)]
    own_fixture(dest);
    assert_eq!(t.locate(), "unknown");
    assert!(t.apply("finalize", &[], &mut lab.log, &lab.cancel).is_err());
    fs::remove_file(dest).unwrap();
    fs::rename(&previous, dest).unwrap();
    fs::write(dest, b"damaged").unwrap();
    assert_eq!(t.locate(), "unknown");
    assert!(t.apply("finalize", &[], &mut lab.log, &lab.cancel).is_err());
    assert_eq!(fs::read(&t.held).unwrap(), DATA);
    t.apply("restore", &[], &mut lab.log, &lab.cancel).unwrap();
    assert_eq!(fs::read(&t.source).unwrap(), DATA);
    assert_eq!(fs::read(dest).unwrap(), b"damaged");
}

#[test]
fn unexpected_partial_is_never_overwritten_or_disposed() {
    let mut lab = Lab::new();
    let t = lab.migration_ticket();
    let dest = t.copy.as_ref().unwrap();
    let part = partial_path(dest, &lab.migrate().expected).unwrap();
    fs::write(&part, b"unrelated").unwrap();
    assert_eq!(t.locate(), "unknown");
    assert!(t.recovery_detail().contains(".part"));
    assert!(t.apply("apply", &[], &mut lab.log, &lab.cancel).is_err());
    assert_eq!(fs::read(&part).unwrap(), b"unrelated");
    assert_eq!(fs::read(&lab.file).unwrap(), DATA);
    assert!(!dest.exists());
}

#[test]
fn hard_links_and_busy_targets_fail_without_affecting_backup() {
    let mut lab = Lab::new();
    let t = lab.migration_ticket();
    lab.apply_ticket(&t);
    let dest = t.copy.as_ref().unwrap();
    let lock = platform::exclusive_item(dest, false).unwrap();
    assert!(t.apply("finalize", &[], &mut lab.log, &lab.cancel).is_err());
    drop(lock);
    fs::hard_link(dest, lab.output.join("duplicate")).unwrap();
    assert!(t.apply("finalize", &[], &mut lab.log, &lab.cancel).is_err());
    assert_eq!(fs::read(&t.held).unwrap(), DATA);
    assert_eq!(fs::read(dest).unwrap(), DATA);
}

#[test]
fn recycle_pin_rejects_existing_protected_and_reserved_destinations() {
    let lab = Lab::new();
    let dest = lab.output.join("sample.txt");
    assert!(pin_restore_parent(&dest, &[]).is_ok());
    assert!(pin_restore_parent(&dest, std::slice::from_ref(&lab.output)).is_err());
    assert!(pin_restore_parent(&lab.file, &[]).is_err());
    let hidden = lab.output.join(VAULT);
    fs::create_dir(&hidden).unwrap();
    assert!(pin_restore_parent(&hidden.join("sample.txt"), &[]).is_err());
}
