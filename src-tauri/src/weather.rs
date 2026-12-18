//! Local storage weather. No drive letters, labels or paths in telemetry keys.
//! One daily observation envelope per volume plus a short rolling alert window.
use super::{Result, Service};
use ds_engine::Volume;
use rusqlite::{params, Connection};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 86400;
const GIB: u64 = 1 << 30;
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
}
impl Limits {
    fn read(p: &str) -> Self {
        let v: serde_json::Value = serde_json::from_str(p).unwrap_or_default();
        Self {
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
// Work in elapsed days, not row numbers. Missing observations are never filled.
fn trend(series: &[Day]) -> Option<Trend> {
    let data = &series[series.len().saturating_sub(30)..];
    if data.len() < 5 || data.last()?.at.saturating_sub(data[0].at) < DAY * 7 / 2 {
        return None;
    }
    let mut rates = vec![];
    let mut smooth = 0.;
    for pair in data.windows(2) {
        let dt = pair[1].at.checked_sub(pair[0].at)? as f64 / DAY as f64;
        if dt <= 0. || dt > 7.0 {
            return None;
        }
        let diff = pair[0].free as f64 - pair[1].free as f64;
        // A short interval across local midnight must not dominate the model.
        let slope = diff / dt.max(0.5);
        let weight = if rates.is_empty() {
            1.
        } else {
            1. - 0.68_f64.powf(dt)
        };
        smooth += weight * (slope - smooth);
        rates.push(slope);
    }
    let typical = median(rates.clone());
    let noise = median(rates.iter().map(|x| (x - typical).abs()).collect()) * 1.4826;
    let n = data.len() as f64;
    let xs: Vec<_> = data
        .iter()
        .map(|p| (p.at - data[0].at) as f64 / DAY as f64)
        .collect();
    let center = xs.iter().sum::<f64>() / n;
    let variance = xs.iter().map(|x| (x - center).powi(2)).sum::<f64>();
    if variance == 0. {
        return None;
    }
    let reg = xs
        .iter()
        .zip(data)
        .map(|(x, p)| (x - center) * -(p.free as f64))
        .sum::<f64>()
        / variance;
    let tail = &rates[rates.len().saturating_sub(7)..];
    let moving = tail.iter().sum::<f64>() / tail.len() as f64;
    let rate = 0.45 * reg + 0.30 * moving + 0.25 * smooth;
    let scale = rate.abs().max(64. * 1024. * 1024.);
    let erratic = noise > 2. * scale || (smooth - reg).abs() > 2.5 * scale;
    let quality = if erratic || data.len() < 8 || *xs.last()? > 2. * n {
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
    let typical = trend(&past);
    let prior = past.last().filter(|d| w.at - d.at <= DAY * 2);
    let limit = typical
        .as_ref()
        .map(|t| t.rate.max(0.) + 3. * t.noise)
        .unwrap_or(0.);
    let fast = peak.is_some_and(|high| high.saturating_sub(v.free) >= l.jump);
    let unusual = prior.is_some_and(|p| {
        let elapsed = (w.at - p.at) as f64 / DAY as f64;
        let delta = p.free.saturating_sub(v.free) as f64;
        delta >= (l.jump as f64).max(limit * elapsed.max(0.25))
            && (typical.is_some() || delta >= 2. * l.jump as f64)
    });
    w.anomaly = fast || unusual;
    w.alert |= w.anomaly;
    past.push(Day {
        date: date.clone(),
        at: w.at,
        free: v.free,
        sky: String::new(),
    });
    let recent = &past[past
        .windows(2)
        .rposition(|p| p[1].at.saturating_sub(p[0].at) > DAY * 7)
        .map_or(0, |i| i + 1)..];
    let model = trend(recent);
    if let Some(t) = &model {
        w.confidence = Some(if w.anomaly { "low" } else { t.quality });
        w.growth = Some(t.rate.round() as i64);
        w.days_left = remaining(v.free, t.rate);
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
impl Service {
    pub fn disk_weather(&self) -> Result<Vec<Weather>> {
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
            for w in &mut all {
                observe(&tx, w, &prefs)?;
            }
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
}
