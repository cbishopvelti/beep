//! The runner's heart: their age, and their resting (minimum) and maximum
//! heart rate, set in Settings ("Heart rate", `ui/heart.rs`) and kept on the
//! phone alone, in `heart.json`. The watch knows none of it.
//!
//! - **From the age**: setting the age sets both rates to what it gives
//!   ([`max_for_age`], 220 less the age; [`min_for_age`], a typical resting
//!   rate), and either can then be changed.
//! - **The percentage**: a heart rate as a share of the maximum (as most
//!   watches and gym charts count it; the resting rate has no part in it),
//!   and the zone it's in ([`Heart::percent`], [`zone`]): the Test page
//!   shows both.
//! - **The resting rate** is kept, set and asked about, and moves nothing
//!   on the Test page.
//! - **What the tests saw**: each result's log is read once for its lowest
//!   and highest heart rate ([`observe`]; kept in `heart.json`'s `seen`).
//!   When one is below the resting rate or above the maximum,
//!   [`refresh`] says so ([`Suggest`]), and the app asks whether to take it
//!   ([`answer`]). One turned down isn't asked again until a test goes past
//!   it.

use crate::beeplog::Log;
use crate::store::{self, LogState, Store, TestResult};
use serde_json::{Map, Value, json};
use std::io;
use std::path::PathBuf;

/// The ranges Settings' steppers keep to: years, and bpm.
pub const AGE: (u32, u32) = (5, 100);
pub const MIN: (u32, u32) = (30, 120);
pub const MAX: (u32, u32) = (100, 230);
/// The least the maximum is above the resting rate, bpm.
pub const GAP: u32 = 10;
/// The confidence a reading needs to count as seen (the result page's 50%).
pub const CONFIDENCE: f64 = 50.0;
/// How many readings must reach a rate for it to count: one stray reading
/// from the sensor isn't the runner's heart.
pub const READINGS: usize = 3;

/// What Settings holds. Each is `None` until set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Heart {
    pub age: Option<u32>,
    /// The resting heart rate, bpm.
    pub min: Option<u32>,
    /// The maximum heart rate, bpm.
    pub max: Option<u32>,
}

/// The maximum heart rate an age gives: 220 less the age.
pub fn max_for_age(age: u32) -> u32 {
    220u32.saturating_sub(age).clamp(MAX.0, MAX.1)
}

/// A typical resting heart rate at an age: it falls through childhood and
/// barely moves in adults.
pub fn min_for_age(age: u32) -> u32 {
    match age {
        0..=9 => 85,
        10..=14 => 75,
        15..=17 => 70,
        _ => 65,
    }
}

impl Heart {
    /// With the age `age`, and both rates as it gives them.
    pub fn with_age(self, age: u32) -> Heart {
        let age = age.clamp(AGE.0, AGE.1);
        Heart {
            age: Some(age),
            min: Some(min_for_age(age)),
            max: Some(max_for_age(age)),
        }
    }

    /// With the resting rate `min`, kept in range and under the maximum.
    pub fn with_min(self, min: u32) -> Heart {
        let top = self.max.map_or(MIN.1, |m| m.saturating_sub(GAP).min(MIN.1));
        Heart {
            min: Some(min.clamp(MIN.0, top.max(MIN.0))),
            ..self
        }
    }

    /// With the maximum `max`, kept in range and over the resting rate.
    pub fn with_max(self, max: u32) -> Heart {
        let bottom = self.min.map_or(MAX.0, |m| (m + GAP).max(MAX.0));
        Heart {
            max: Some(max.clamp(bottom.min(MAX.1), MAX.1)),
            ..self
        }
    }

    /// `bpm` as a percentage of the maximum. `None` with no maximum. Above
    /// the maximum goes past 100.
    pub fn percent(&self, bpm: u32) -> Option<u32> {
        Some(self.percent_of(f64::from(bpm))?.round() as u32)
    }

    /// [`Heart::percent`], unrounded, of a rate between two readings.
    pub fn percent_of(&self, bpm: f64) -> Option<f64> {
        let max = f64::from(self.max?);
        if max <= 0.0 {
            return None;
        }
        Some((bpm / max * 100.0).clamp(0.0, 999.0))
    }

    /// Where an interval's hard part should have the heart rate, bpm,
    /// inclusive: 90 to 95% of the maximum ([`HARD`]). `None` with no
    /// maximum.
    pub fn hard(&self) -> Option<(u32, u32)> {
        let max = self.max.filter(|&m| m > 0)?;
        Some(((max * HARD.0).div_ceil(100), max * HARD.1 / 100))
    }

    /// Where its recovery should bring it down to, bpm: about 70% of the
    /// maximum ([`RECOVERY`]).
    pub fn recovery(&self) -> Option<u32> {
        let max = self.max.filter(|&m| m > 0)?;
        Some((max * RECOVERY + 50) / 100)
    }

    /// Where each zone begins, bpm: zone 1's, zone 2's... zone 5's. Half a
    /// percent under [`ZONE_FROM`]'s, as [`Heart::percent`] is rounded, so a
    /// rate over one is in the zone the rest of the app says it is. `None`
    /// with no maximum.
    pub fn zone_starts(&self) -> Option<[f64; 5]> {
        let max = f64::from(self.max.filter(|&m| m > 0)?);
        Some(ZONE_FROM.map(|from| max * (f64::from(from) - 0.5) / 100.0))
    }
}

/// Interval training's targets, percent of the maximum: a hard part's
/// range, and what a recovery comes down to (the 4 x 4 minutes of Helgerud
/// and Hoff's studies).
pub const HARD: (u32, u32) = (90, 95);
pub const RECOVERY: u32 = 70;

/// The percentage each zone begins at: zone 1's, zone 2's... zone 5's.
pub const ZONE_FROM: [u32; 5] = [50, 60, 70, 80, 90];

/// The zone a percentage is in: 1 from 50%, 2 from 60%, 3 from 70%, 4 from
/// 80%, 5 from 90% ([`ZONE_FROM`]); 0 below them.
pub fn zone(percent: u32) -> u8 {
    ZONE_FROM.iter().filter(|&&from| percent >= from).count() as u8
}

/// The lowest and highest heart rate a log shows, bpm: among its readings
/// during the test with confidence of at least [`CONFIDENCE`] and a rate a
/// heart has ([`MIN`]'s bottom to [`MAX`]'s top), the lowest and highest
/// that [`READINGS`] of them reach. `None` with fewer readings than that.
pub fn observe(log: &Log) -> Option<(u32, u32)> {
    let mut rates: Vec<u32> = log
        .samples
        .iter()
        .filter(|s| s.t >= 0.0 && s.conf >= CONFIDENCE)
        .filter(|s| (f64::from(MIN.0)..=f64::from(MAX.1)).contains(&s.bpm))
        .map(|s| s.bpm.round() as u32)
        .collect();
    if rates.len() < READINGS {
        return None;
    }
    rates.sort_unstable();
    Some((rates[READINGS - 1], rates[rates.len() - READINGS]))
}

/// Which of the two rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Min,
    Max,
}

/// A rate a test saw past the one saved: `seen` is below the resting rate
/// `saved`, or above the maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suggest {
    pub which: Which,
    pub seen: u32,
    pub saved: u32,
}

impl Suggest {
    /// The pop-up's title and words.
    pub fn words(&self) -> (String, String) {
        let Suggest { seen, saved, .. } = *self;
        match self.which {
            Which::Max => (
                "Update your maximum heart rate?".into(),
                format!(
                    "A test saw your heart rate reach {seen} bpm, above the maximum of {saved} \
                     in Settings."
                ),
            ),
            Which::Min => (
                "Update your resting heart rate?".into(),
                format!(
                    "A test saw your heart rate as low as {seen} bpm, below the resting rate of \
                     {saved} in Settings."
                ),
            ),
        }
    }
}

fn path(store: &Store) -> PathBuf {
    store.dir().join("heart.json")
}

fn read(store: &Store) -> Map<String, Value> {
    store::read_object(&path(store))
}

fn number(o: &Map<String, Value>, key: &str, (lo, hi): (u32, u32)) -> Option<u32> {
    let n = u32::try_from(o.get(key)?.as_u64()?).ok()?;
    (lo..=hi).contains(&n).then_some(n)
}

fn heart_of(o: &Map<String, Value>) -> Heart {
    Heart {
        age: number(o, "age", AGE),
        min: number(o, "min", MIN),
        max: number(o, "max", MAX),
    }
}

/// What Settings holds.
pub fn load(store: &Store) -> Heart {
    heart_of(&read(store))
}

/// Saves what Settings holds. A rate that changed is no longer one the
/// runner turned a suggestion down for, so that's forgotten with it.
pub fn save(store: &Store, heart: Heart) -> io::Result<()> {
    store::update_json(&path(store), |o| {
        let old = heart_of(o);
        for (key, value) in [("age", heart.age), ("min", heart.min), ("max", heart.max)] {
            match value {
                Some(v) => o.insert(key.into(), v.into()),
                None => o.remove(key),
            };
        }
        if let Some(Value::Object(kept)) = o.get_mut("kept") {
            if old.min != heart.min {
                kept.remove("min");
            }
            if old.max != heart.max {
                kept.remove("max");
            }
        }
    })
}

/// The lowest and highest each result's log shows, by its name (`null` for
/// a log with too few readings).
fn seen_of(o: &Map<String, Value>) -> Map<String, Value> {
    match o.get("seen") {
        Some(Value::Object(s)) => s.clone(),
        _ => Map::new(),
    }
}

fn pair(v: &Value) -> Option<(u32, u32)> {
    let a = v.as_array()?;
    let n = |i: usize| u32::try_from(a.get(i)?.as_u64()?).ok();
    Some((n(0)?, n(1)?))
}

/// Reads the logs of `results` not read before (and forgets those of
/// results no longer here), then says what the tests saw past the saved
/// rates, the maximum first: `None` when nothing is, or it was turned down.
pub fn refresh(store: &Store, results: &[TestResult]) -> Option<Suggest> {
    let o = read(store);
    let old = seen_of(&o);
    let mut seen = Map::new();
    for r in results {
        let f = &r.entry.f;
        if let Some(v) = old.get(f) {
            seen.insert(f.clone(), v.clone());
        } else if r.log == LogState::Complete {
            let v = match store.log(f).as_ref().and_then(observe) {
                Some((lo, hi)) => json!([lo, hi]),
                None => Value::Null,
            };
            seen.insert(f.clone(), v);
        }
    }
    if seen != old
        && let Err(e) = store::update_json(&path(store), |o| {
            o.insert("seen".into(), Value::Object(seen.clone()));
        })
    {
        log::warn!("heart.json: {e}");
    }
    let heart = heart_of(&o);
    let kept = |key: &str| {
        o.get("kept")
            .and_then(|k| k.get(key))
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
    };
    let pairs: Vec<(u32, u32)> = seen.values().filter_map(pair).collect();
    let highest = pairs.iter().map(|p| p.1).max();
    let lowest = pairs.iter().map(|p| p.0).min();
    if let (Some(saved), Some(hi)) = (heart.max, highest)
        && hi > saved
        && kept("max").is_none_or(|k| hi > k)
    {
        return Some(Suggest {
            which: Which::Max,
            seen: hi,
            saved,
        });
    }
    if let (Some(saved), Some(lo)) = (heart.min, lowest)
        && lo < saved
        && kept("min").is_none_or(|k| lo < k)
    {
        return Some(Suggest {
            which: Which::Min,
            seen: lo,
            saved,
        });
    }
    None
}

/// The runner's answer to `s`: `take` saves the rate seen; otherwise the
/// saved one is kept, and not asked about again until a test goes past
/// what was seen.
pub fn answer(store: &Store, s: Suggest, take: bool) -> io::Result<()> {
    if take {
        let heart = load(store);
        let heart = match s.which {
            // The other rate gives way, should the two meet.
            Which::Max => Heart {
                max: Some(s.seen.clamp(MAX.0, MAX.1)),
                min: heart.min.map(|m| m.min(s.seen.saturating_sub(GAP))),
                ..heart
            },
            Which::Min => Heart {
                min: Some(s.seen.clamp(MIN.0, MIN.1)),
                max: heart.max.map(|m| m.max(s.seen + GAP)),
                ..heart
            },
        };
        save(store, heart)
    } else {
        let key = match s.which {
            Which::Min => "min",
            Which::Max => "max",
        };
        store::update_json(&path(store), |o| {
            let kept = o.entry("kept").or_insert_with(|| json!({}));
            if let Value::Object(kept) = kept {
                kept.insert(key.into(), s.seen.into());
            } else {
                *kept = json!({ key: s.seen });
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beeplog;

    #[test]
    fn the_age_gives_both_rates() {
        assert_eq!(max_for_age(35), 185);
        assert_eq!(min_for_age(35), 65);
        assert_eq!(min_for_age(8), 85);
        let h = Heart::default().with_age(40);
        assert_eq!((h.age, h.min, h.max), (Some(40), Some(65), Some(180)));
        // Either can be changed after, and they never cross.
        let h = h.with_max(192);
        assert_eq!(h.max, Some(192));
        assert_eq!(h.with_min(300).min, Some(120));
        assert_eq!(h.with_max(0).max, Some(100));
        let low = Heart {
            max: Some(105),
            ..h
        };
        assert_eq!(low.with_min(110).min, Some(95));
        let high = Heart {
            min: Some(118),
            ..h
        };
        assert_eq!(high.with_max(100).max, Some(128));
    }

    #[test]
    fn the_percentage_is_of_the_maximum_and_the_zones_go_by_tens() {
        let h = Heart {
            age: None,
            min: Some(60),
            max: Some(180),
        };
        assert_eq!(h.percent(60), Some(33));
        assert_eq!(h.percent(90), Some(50));
        assert_eq!(h.percent(120), Some(67));
        assert_eq!(h.percent(162), Some(90));
        assert_eq!(h.percent(180), Some(100));
        assert_eq!(h.percent(189), Some(105));
        // A 35 year old's 147 of 185: 79%, zone 3.
        let h35 = Heart {
            age: Some(35),
            min: Some(65),
            max: Some(185),
        };
        assert_eq!(h35.percent(147).map(|p| (p, zone(p))), Some((79, 3)));
        // Each zone starts between the last whole rate in the one before
        // and its own first.
        for (i, from) in h35.zone_starts().unwrap().into_iter().enumerate() {
            let zone_of = |bpm: f64| zone(h35.percent(bpm as u32).unwrap());
            assert_eq!(zone_of(from.floor()), i as u8, "{from}");
            assert_eq!(zone_of(from.ceil()), i as u8 + 1, "{from}");
        }
        assert_eq!(Heart::default().zone_starts(), None);
        // Each zone from its own percentage ([`ZONE_FROM`]), none below
        // the first.
        for (i, from) in ZONE_FROM.into_iter().enumerate() {
            assert_eq!(zone(from), i as u8 + 1);
            assert_eq!(zone(from - 1), i as u8);
            assert_eq!(zone(from + 9), i as u8 + 1);
        }
        assert_eq!((zone(0), zone(100), zone(250)), (0, 5, 5));
        // The resting rate has no part in it.
        let h = Heart { min: None, ..h };
        assert_eq!(h.percent(90), Some(50));
        assert_eq!(h.percent(120), Some(67));
        assert_eq!(Heart::default().percent(90), None);
        assert_eq!(
            [0, 49, 50, 59, 60, 70, 80, 89, 90, 100, 130].map(zone),
            [0, 0, 1, 1, 2, 3, 4, 4, 5, 5, 5]
        );
    }

    fn log_of(rates: &[(u32, u32)]) -> beeplog::Log {
        let mut text = String::from("start,1700000000000,20,0\n");
        for (i, (bpm, conf)) in rates.iter().enumerate() {
            text.push_str(&format!("{i}.0,{bpm},{conf},1,1,0\n"));
        }
        beeplog::parse(&text)
    }

    #[test]
    fn a_log_shows_what_three_readings_reach() {
        // One stray 210 and one stray 40 aren't the runner's heart; nor are
        // readings the sensor wasn't sure of, or rates no heart has.
        let log = log_of(&[
            (40, 90),
            (95, 90),
            (96, 90),
            (97, 90),
            (150, 90),
            (181, 90),
            (182, 90),
            (183, 90),
            (210, 90),
            (200, 20),
            (201, 20),
            (202, 20),
            (255, 90),
            (0, 0),
        ]);
        assert_eq!(observe(&log), Some((96, 182)));
        assert_eq!(observe(&log_of(&[(150, 90), (151, 90)])), None);
    }

    #[test]
    fn it_is_kept_and_a_bad_file_is_nothing_set() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(load(&store), Heart::default());
        let h = Heart::default().with_age(30).with_max(195);
        save(&store, h).unwrap();
        assert_eq!(load(&store), h);
        std::fs::write(
            dir.path().join("heart.json"),
            r#"{"age":"x","min":5,"max":900}"#,
        )
        .unwrap();
        assert_eq!(load(&store), Heart::default());
        std::fs::write(dir.path().join("heart.json"), "[1]").unwrap();
        assert_eq!(load(&store), Heart::default());
    }
}
