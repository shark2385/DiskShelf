//! cargo run --release --example measure -- 10000
//! Fixture creation is outside the scan timer. Only a private tempdir is used.
use ds_engine::{scan, Control};
use std::{env, fs, time::Instant};
#[cfg(target_os = "linux")]
fn load() -> (f64, i64) {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    // SAFETY: POSIX initializes usage after a successful call.
    let info = unsafe {
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()), 0);
        usage.assume_init()
    };
    let as_sec = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    (
        as_sec(info.ru_utime) + as_sec(info.ru_stime),
        info.ru_maxrss,
    )
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count: usize = env::args()
        .nth(1)
        .unwrap_or_else(|| "1000".into())
        .parse()?;
    assert!((1..=1_000_000).contains(&count));
    // Large metadata stress runs can use empty files with one data file per directory.
    let sparse = env::args().nth(2).as_deref() == Some("--metadata");
    let fixture = tempfile::tempdir()?;
    let root = fixture.path().join("test");
    fs::create_dir(&root)?;
    for i in 0..count {
        let dir = root.join(format!("batch-{:05}", i / 100));
        if i % 100 == 0 {
            fs::create_dir(&dir)?;
        }
        let file = dir.join(format!("file-{i:06}.txt"));
        if sparse && i % 100 != 0 {
            fs::File::create(file)?;
        } else {
            fs::write(file, format!("{i:064}"))?;
        }
    }
    #[cfg(target_os = "linux")]
    let before = load();
    let start = Instant::now();
    let snapshot = scan(
        &fixture.path().join("scan.db"),
        &root,
        &[],
        2,
        &Control::default(),
    )?;
    let elapsed = start.elapsed().as_secs_f64();
    assert_eq!(snapshot.files, count as u64);
    assert_eq!(
        snapshot.bytes,
        64 * if sparse { count.div_ceil(100) } else { count } as u64
    );
    assert_eq!(snapshot.skipped, 0);
    println!(
        "files={} dirs={} bytes={} threads=2 time={:.4}s",
        snapshot.files, snapshot.dirs, snapshot.bytes, elapsed
    );
    #[cfg(target_os = "linux")]
    {
        let after = load();
        println!(
            "process_peak_rss={} KiB scan_cpu={:.4}s utilization={:.1}% (one full core=100%)",
            after.1,
            after.0 - before.0,
            (after.0 - before.0) * 100. / elapsed
        );
    }
    Ok(())
}
