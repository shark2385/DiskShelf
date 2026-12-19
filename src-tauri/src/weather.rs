//! Local storage weather. No drive letters, labels or paths in telemetry keys.
//! One daily observation envelope per volume plus a short rolling alert window.
use super::{Result, Service};
use ds_engine::Volume;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 86400;
const GIB: u64 = 1 << 30;
const MIN_DAYS: usize = 5;
const MIN_SPAN: u64 = 84 * 3600;
const GAP: u64 = 7 * DAY;
#[derive(Serialize, Debug, Clone)]
struct Day {
    date: String,
    at: u64,
    free: u64,
    sky: String,
}
#[derive(Serialize, Debug)]
struct Outlook {
    sky: &'static str,
    free: u64,
}
#[derive(Serialize, Debug)]
pub struct Weather {
    #[serde(flatten)]
    pub volume: Volume,
    at: u64,
    sky: &'static str,
    today: Option<i64>,
    since: Option<u64>,
    alert: bool,
    anomaly: bool,
    depletion_alert: bool,
    sample_days: usize,
    sample_hours: u64,
    growth: Option<i64>,
    days_left: Option<u32>,
    confidence: Option<&'static str>,
    forecast: Vec<Outlook>,
    history: Vec<Day>,
    recording: bool,
}
struct Limits {
    used: u64,
    jump: u64,
    days: u32,
}
impl Limits {
    fn read(p: &str) -> Self {
        let v: serde_json::Value = serde_json::from_str(p).unwrap_or_default();
        Self {
            days: v["warnDays"].as_u64().unwrap_or(7).clamp(1, 30) as u32,
            used: v["warnUsed"].as_u64().unwrap_or(90).clamp(50, 99),
            jump: v["warnGiB"].as_u64().unwrap_or(2).clamp(1, 100) * GIB,
        }
    }
}
struct Trend {
    rate: f64,
    quality: &'static str,
    noise: f64,
    erratic: bool,
}
fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    (samples[(n - 1) / 2] + samples[n / 2]) / 2.
}
// History can span offline periods. Both the UI and the estimator must use the
// same suffix, even after the clock is adjusted backwards or a drive is unplugged.
fn contiguous(series: &[Day]) -> &[Day] {
    let tail = &series[series.len().saturating_sub(30)..];
    let cut = tail
        .windows(2)
        .rposition(|p| p[1].at <= p[0].at || p[1].at - p[0].at > GAP);
    &tail[cut.map_or(0, |i| i + 1)..]
}

// Work in elapsed days. Missing observations are never filled.
fn trend(data: &[Day]) -> Option<Trend> {
    if data.len() < MIN_DAYS || data.last()?.at.checked_sub(data[0].at)? < MIN_SPAN {
        return None;
    }
    let mut rates = vec![];
    for pair in data.windows(2) {
        let dt = pair[1].at.checked_sub(pair[0].at)? as f64 / DAY as f64;
        if dt <= 0. || dt > 7.0 {
            return None;
        }
        let diff = pair[0].free as f64 - pair[1].free as f64;
        rates.push((diff / dt.max(0.5), dt));
    }
    let typical = median(rates.iter().map(|p| p.0).collect());
    let noise = median(rates.iter().map(|p| (p.0 - typical).abs()).collect()) * 1.4826;
    // One large migration, download or cleanup changes the current free space,
    // but should not be extrapolated as a recurring daily event. Fit the slope
    // on bounded intervals and anchor the prediction at the unmodified reading.
    let limit = (4. * noise).max(GIB as f64);
    let mut smooth = 0.;
    let mut elapsed = 0.;
    let mut fitted = 0.;
    let mut recent_shock = false;
    let mut points = vec![(0., 0.)];
    let count = rates.len();
    for (i, (rate, dt)) in rates.iter_mut().enumerate() {
        if (*rate - typical).abs() > limit {
            *rate = typical;
            recent_shock |= i + 3 >= count;
        }
        let weight = if i == 0 { 1. } else { 1. - 0.68_f64.powf(*dt) };
        smooth += weight * (*rate - smooth);
        elapsed += *dt;
        fitted += *dt * *rate;
        points.push((elapsed, fitted));
    }
    let n = data.len() as f64;
    let center = points.iter().map(|p| p.0).sum::<f64>() / n;
    let variance = points.iter().map(|p| (p.0 - center).powi(2)).sum::<f64>();
    if variance == 0. {
        return None;
    }
    let reg = points.iter().map(|p| (p.0 - center) * p.1).sum::<f64>() / variance;
    let tail = &rates[rates.len().saturating_sub(7)..];
    let moving = tail.iter().map(|p| p.0).sum::<f64>() / tail.len() as f64;
    let rate = 0.45 * reg + 0.30 * moving + 0.25 * smooth;
    let scale = rate.abs().max(64. * 1024. * 1024.);
    let erratic = noise > 2. * scale || (smooth - reg).abs() > 2.5 * scale;
    let quality = if recent_shock || erratic || data.len() < 8 || elapsed > 2. * n {
        "low"
    } else if data.len() >= 15 && noise < 0.5 * scale && (reg - moving).abs() < scale {
        "high"
    } else {
        "medium"
    };
    Some(Trend {
        rate,
        quality,
        noise,
        erratic,
    })
}
fn remaining(free: u64, rate: f64) -> Option<u32> {
    if free == 0 {
        return Some(0);
    }
    if rate <= 0. {
        return None;
    }
    Some((free as f64 / rate).ceil().min(u32::MAX as f64) as u32)
}
fn sky(total: u64, free: u64, left: Option<u32>, anomaly: bool, uncertain: bool) -> &'static str {
    let fraction = free as f64 / total.max(1) as f64;
    let days = left.unwrap_or(u32::MAX);
    if fraction <= 0.025 || days <= 2 || (anomaly && fraction <= 0.12) {
        "storm"
    } else if fraction <= 0.08 || days <= 7 || anomaly {
        "downpour"
    } else if fraction <= 0.15 || days <= 14 || free < (2 * GIB).min(total / 4) {
        "rain"
    } else if uncertain {
        "fog"
    } else if fraction <= 0.25 || days <= 30 || free < (8 * GIB).min(total / 3) {
        "overcast"
    } else if fraction <= 0.42 || days <= 60 || free < (20 * GIB).min(total / 2) {
        "cloudy"
    } else {
        "clear"
    }
}
fn current(volume: Volume, at: u64, l: &Limits) -> Weather {
    let alert = volume.total > 0
        && (volume.total.saturating_sub(volume.free) as u128) * 100
            >= (volume.total as u128) * l.used as u128;
    let sky = sky(volume.total, volume.free, None, false, false);
    Weather {
        volume,
        at,
        sky,
        today: None,
        since: None,
        alert,
        anomaly: false,
        depletion_alert: false,
        sample_days: 0,
        sample_hours: 0,
        growth: None,
        days_left: None,
        confidence: None,
        forecast: vec![],
        history: vec![],
        recording: false,
    }
}
fn init(db: &Connection, at: u64) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS daily(id TEXT,day TEXT,first_at INTEGER,start INTEGER,at INTEGER,free INTEGER,total INTEGER,sky TEXT,PRIMARY KEY(id,day));
        CREATE TABLE IF NOT EXISTS recent(id TEXT,bucket INTEGER,at INTEGER,free INTEGER,PRIMARY KEY(id,bucket));")?;
    db.execute(
        "DELETE FROM recent WHERE at<? OR at>?",
        params![at.saturating_sub(3600), at],
    )?;
    db.execute(
        "DELETE FROM daily WHERE at<?",
        [at.saturating_sub(366 * DAY)],
    )?;
    Ok(())
}
fn observe(db: &Connection, w: &mut Weather, l: &Limits) -> rusqlite::Result<()> {
    let v = &w.volume;
    if v.identity.is_empty() || v.total == 0 || v.total < v.free {
        return Ok(());
    }
    let id = &v.identity;
    let date: String = db.query_row("SELECT date(?,'unixepoch','localtime')", [w.at], |r| {
        r.get(0)
    })?;
    let mut stmt=db.prepare("SELECT day,at,free,sky FROM daily WHERE id=? AND total=? AND day<? AND at<? ORDER BY day DESC LIMIT 60")?;
    let mut past = stmt
        .query_map(params![id, v.total, date, w.at], |r| {
            Ok(Day {
                date: r.get(0)?,
                at: r.get(1)?,
                free: r.get(2)?,
                sky: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    past.reverse();
    let peak: Option<u64> = db.query_row(
        "SELECT MAX(free) FROM recent WHERE id=? AND at>=? AND at<=?",
        params![id, w.at.saturating_sub(3600), w.at],
        |r| r.get(0),
    )?;
    let typical = trend(contiguous(&past));
    let prior = past.last().filter(|d| w.at - d.at <= DAY * 2);
    let limit = typical
        .as_ref()
        .map(|t| t.rate.max(0.) + 3. * t.noise)
        .unwrap_or(0.);
    let fast = peak.is_some_and(|high| high.saturating_sub(v.free) >= l.jump);
    let unusual = prior.is_some_and(|p| {
        let elapsed = (w.at - p.at) as f64 / DAY as f64;
        let delta = p.free.saturating_sub(v.free) as f64;
        delta >= l.jump as f64
            && if typical.is_some() {
                // Avoid flagging a steady daily trend as anomalous at equality.
                delta > limit * elapsed.max(0.25) + 0.1 * l.jump as f64
            } else {
                delta >= 2. * l.jump as f64
            }
    });
    w.anomaly = fast || unusual;
    w.alert |= w.anomaly;
    past.push(Day {
        date: date.clone(),
        at: w.at,
        free: v.free,
        sky: String::new(),
    });
    let recent = contiguous(&past);
    w.sample_days = recent.len();
    w.sample_hours = w.at.saturating_sub(recent[0].at) / 3600;
    let model = trend(recent);
    if let Some(t) = &model {
        w.confidence = Some(if w.anomaly { "low" } else { t.quality });
        w.growth = Some(t.rate.round() as i64);
        w.days_left = remaining(v.free, t.rate);
        w.depletion_alert = w.days_left.is_some_and(|days| days <= l.days);
        w.alert |= w.depletion_alert;
        for i in 1..=5 {
            let free = (v.free as f64 - t.rate * i as f64)
                .round()
                .clamp(0., v.total as f64) as u64;
            w.forecast.push(Outlook {
                sky: sky(
                    v.total,
                    free,
                    remaining(free, t.rate),
                    false,
                    t.erratic || w.anomaly,
                ),
                free,
            });
        }
    }
    w.sky = sky(
        v.total,
        v.free,
        w.days_left,
        w.anomaly,
        model.is_some_and(|t| t.erratic),
    );
    let (first,start):(u64,u64)=db.query_row("INSERT INTO daily VALUES(?,?,?,?,?,?,?,?)
      ON CONFLICT(id,day) DO UPDATE SET at=excluded.at,free=excluded.free,total=excluded.total,sky=excluded.sky RETURNING first_at,start",
      params![id,date,w.at,v.free,w.at,v.free,v.total,w.sky],|r|Ok((r.get(0)?,r.get(1)?)))?;
    if first < w.at {
        w.today = Some(v.free as i64 - start as i64);
        w.since = Some(first);
    }
    db.execute("INSERT INTO recent VALUES(?,?,?,?) ON CONFLICT(id,bucket) DO UPDATE SET free=max(free,excluded.free)",params![id,w.at/60,w.at,v.free])?;
    if let Some(day) = past.last_mut() {
        day.sky = w.sky.into();
    }
    past.reverse();
    w.history = past;
    w.recording = true;
    Ok(())
}
// A cloned or aliased volume can appear twice with the same identity.
// Never merge two simultaneously mounted devices into the same history.
fn persist_unique(db: &Connection, all: &mut [Weather], prefs: &Limits) -> rusqlite::Result<()> {
    for i in 0..all.len() {
        if !all
            .iter()
            .enumerate()
            .any(|(j, v)| j != i && v.volume.identity == all[i].volume.identity)
        {
            observe(db, &mut all[i], prefs)?;
        }
    }
    Ok(())
}
impl Service {
    pub fn disk_weather(&self) -> Result<Vec<Weather>> {
        // Serialize overlapping scheduler, window and IPC observations so the
        // older sample cannot overwrite a more recent transaction.
        static READ: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _sequence = READ
            .lock()
            .map_err(|_| "Previous weather measurement failed")?;
        let prefs = Limits::read(&self.get_settings()?);
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "System clock unavailable")?
            .as_secs();
        let mut all: Vec<_> = self
            .volumes()?
            .into_iter()
            .filter(|v| v.total > 0 && v.free <= v.total)
            .map(|v| current(v, at, &prefs))
            .collect();
        // If SQLite is read-only or full, still expose live capacity, never guessed history.
        let mut persist = || -> rusqlite::Result<()> {
            let mut db = Connection::open(self.folder.join("weather.sqlite3"))?;
            let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            init(&tx, at)?;
            persist_unique(&tx, &mut all, &prefs)?;
            tx.commit()
        };
        if persist().is_err() {
            for w in &mut all {
                *w = current(w.volume.clone(), at, &prefs);
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reading(db: &Connection, id: &str, day: u64, free: u64) -> Weather {
        let at = 1_700_000_000 + day * DAY;
        let limits = Limits::read("{}");
        init(db, at).unwrap();
        let mut w = current(
            Volume {
                identity: id.into(),
                root: "E:\\".into(),
                free: free * GIB,
                total: 100 * GIB,
                ..Default::default()
            },
            at,
            &limits,
        );
        observe(db, &mut w, &limits).unwrap();
        w
    }
    #[test]
    fn five_observed_days_only_and_no_drive_letter_leakage() {
        let f = tempfile::NamedTempFile::new().unwrap();
        let db = Connection::open(f.path()).unwrap();
        for n in 0..4 {
            let w = reading(&db, "vol-1", n, 60 - n);
            assert!(w.forecast.is_empty() && w.days_left.is_none());
        }
        drop(db);
        let db = Connection::open(f.path()).unwrap();
        let w = reading(&db, "vol-1", 4, 56);
        assert_eq!(w.forecast.len(), 5);
        assert_eq!(w.forecast[4].free, 51 * GIB);
        assert_eq!(w.days_left, Some(56));
        assert_eq!(reading(&db, "vol-2", 4, 56).history.len(), 1);
        assert!(reading(&db, "vol-1", 25, 30).forecast.is_empty());
        assert!(!serde_json::to_string(&w).unwrap().contains("vol-1"));
    }
    #[test]
    fn intraday_drop_triggers_and_recovery_clears_alert() {
        let db = Connection::open_in_memory().unwrap();
        let w = reading(&db, "disk", 0, 70);
        assert!(w.today.is_none() && !w.alert);
        let mut drop = current(
            Volume {
                free: 65 * GIB,
                ..w.volume.clone()
            },
            w.at + 90,
            &Limits::read("{}"),
        );
        observe(&db, &mut drop, &Limits::read("{}")).unwrap();
        assert!(drop.alert && drop.anomaly);
        assert_eq!(drop.today, Some(-5 * (GIB as i64)));
        assert_eq!(drop.history.len(), 1);
        let mut recovered = current(w.volume, w.at + 150, &Limits::read("{}"));
        observe(&db, &mut recovered, &Limits::read("{}")).unwrap();
        assert!(!recovered.alert);
        assert_eq!(recovered.today, Some(0));
    }
    #[test]
    fn thresholds_and_non_depleting_storage() {
        assert_eq!(remaining(100, -2.), None);
        assert_eq!(sky(100 * GIB, 80 * GIB, None, false, false), "clear");
        assert_eq!(sky(100 * GIB, 35 * GIB, None, false, false), "cloudy");
        assert_eq!(sky(100 * GIB, 22 * GIB, None, false, false), "overcast");
        assert_eq!(sky(100 * GIB, 11 * GIB, None, false, false), "rain");
        assert_eq!(sky(100 * GIB, 6 * GIB, None, false, false), "downpour");
        assert_eq!(sky(100 * GIB, GIB, None, false, false), "storm");
        assert_eq!(sky(100 * GIB, 55 * GIB, None, false, true), "fog");
        let v = Volume {
            total: 100,
            free: 22,
            ..Default::default()
        };
        assert!(current(v, 1, &Limits::read(r#"{"warnUsed":75}"#)).alert);
        let db = Connection::open_in_memory().unwrap();
        for i in 0..12 {
            let w = reading(&db, "disk", i, 50 + i);
            assert!(w.days_left.is_none());
        }
    }

    #[test]
    fn eligibility_follows_active_segment_and_span_not_history_length() {
        let db = Connection::open_in_memory().unwrap();
        for n in 0..7 {
            reading(&db, "vol", n, 80 - n);
        }
        let cold = reading(&db, "vol", 15, 45);
        assert_eq!(
            (cold.sample_days, cold.sample_hours, cold.history.len()),
            (1, 0, 8)
        );
        assert!(cold.forecast.is_empty() && cold.confidence.is_none());
        for n in 16..19 {
            assert!(reading(&db, "vol", n, 60 - n).forecast.is_empty());
        }
        let warm = reading(&db, "vol", 19, 41);
        assert_eq!((warm.sample_days, warm.sample_hours), (5, 96));
        assert_eq!(warm.forecast.len(), 5);
        let mut observations: Vec<_> = warm.history.into_iter().rev().collect();
        observations.last_mut().unwrap().at -= 12 * 3600 + 1;
        assert!(trend(contiguous(&observations)).is_none());
        observations.last_mut().unwrap().at += 1;
        assert!(trend(contiguous(&observations)).is_some());
    }

    #[test]
    fn one_off_recovery_or_download_changes_level_not_daily_rate() {
        let db = Connection::open_in_memory().unwrap();
        for n in 0..16 {
            reading(&db, "vol", n, 60 - n);
        }
        let clean = reading(&db, "vol", 16, 84);
        assert_eq!(clean.forecast[4].free, 79 * GIB);
        assert_eq!(clean.confidence, Some("low"));
        let download = reading(&db, "vol", 17, 43);
        assert_eq!(download.forecast[4].free, 38 * GIB);
        assert!(download.anomaly && download.alert);
        let steady = reading(&db, "vol", 18, 42);
        assert!(!steady.anomaly);
        assert_eq!(steady.growth, Some(GIB as i64));
    }

    #[test]
    fn depletion_warning_is_separate_from_usage_and_growth_warnings() {
        let db = Connection::open_in_memory().unwrap();
        for n in 0..8 {
            reading(&db, "vol", n, 30 - 2 * n);
        }
        let normal = reading(&db, "vol", 8, 14);
        assert_eq!(normal.days_left, Some(7));
        assert!(normal.alert && normal.depletion_alert && !normal.anomaly);
        let limits = Limits::read(r#"{"warnDays":3}"#);
        let mut relaxed = current(normal.volume, normal.at + 10, &limits);
        observe(&db, &mut relaxed, &limits).unwrap();
        assert!(!relaxed.alert && !relaxed.depletion_alert);
        assert!(relaxed
            .forecast
            .iter()
            .all(|p| p.free <= relaxed.volume.total));
    }

    #[test]
    fn simultaneous_ambiguous_volume_ids_only_receive_live_capacity() {
        let db = Connection::open_in_memory().unwrap();
        init(&db, 1_700_000_000).unwrap();
        let limits = Limits::read("{}");
        let mut list: Vec<_> = ["same", "same", "", "single"]
            .into_iter()
            .map(|id| {
                current(
                    Volume {
                        identity: id.into(),
                        total: 100 * GIB,
                        free: 42 * GIB,
                        ..Default::default()
                    },
                    1_700_000_000,
                    &limits,
                )
            })
            .collect();
        persist_unique(&db, &mut list, &limits).unwrap();
        assert!(list[..3]
            .iter()
            .all(|w| !w.recording && w.history.is_empty() && w.forecast.is_empty()));
        assert_eq!(list[3].sample_days, 1);
        let count: usize = db
            .query_row("SELECT COUNT(*) FROM daily", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
    #[test]
    fn moving_a_volume_to_a_new_letter_keeps_its_readings() {
        let db = Connection::open_in_memory().unwrap();
        let first = reading(&db, "vol", 0, 43);
        let limits = Limits::read("{}");
        let mut renamed = current(
            Volume {
                root: "D:\\".into(),
                free: 44 * GIB,
                ..first.volume
            },
            first.at + DAY,
            &limits,
        );
        observe(&db, &mut renamed, &limits).unwrap();
        assert_eq!(renamed.sample_days, 2);
        assert_eq!(renamed.history[1].free, 43 * GIB);
        assert_eq!(renamed.history[0].free, 44 * GIB);
    }
}
