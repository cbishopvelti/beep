//! The port of `lib.js`'s tables (`src/tables.rs`) gives what `lib.js`
//! gives: `tests/fixtures/tables.json` at the repo root is `position` and
//! `result` at the start of every shuttle (and past the end) of each course
//! and speed progression, as node worked them out from `lib.js` itself
//! (`tests/fixtures/beeplog/make.js`, which GitHub checks is up to date):
//! the presets on 20 and 15 m, other courses, custom speeds (`p` as
//! `[start, inc]`, its JSON form), 8.5, 9.0, 9.5... (`p` 4) on 20, 15 and
//! 18 m, the UK police 15 m test (`p` 3, its own table, always on 15
//! m), and custom tables (`p` its text, `"t8.5x7;9x8;9.5x8"`): one of 3
//! levels and one of 21 with uneven shuttles, on 20 m and another course,
//! and alternating levels (`p` `"a2x50:0"`) on each of those.

use beep_android::tables::{self, Prog};
use std::path::Path;

#[test]
fn position_and_result_are_lib_jss_for_every_shuttle() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/tables.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    // A table's line, then a line a row. The numbers are read with
    // str::parse, which rounds correctly (serde_json's f64 can be a bit
    // off, which moves a boundary), so each is exactly lib.js's.
    let mut seen: Vec<(u32, Prog, usize)> = Vec::new();
    for line in text.lines() {
        if line.starts_with("{") {
            let g: serde_json::Value = serde_json::from_str(&format!("{line}]}}")).unwrap();
            let m = g["m"].as_u64().unwrap() as u32;
            let p = Prog::from_json(&g["p"])
                .unwrap_or_else(|| panic!("progression {}: the phone hasn't got it", g["p"]));
            seen.push((m, p, 0));
            continue;
        }
        let Some(row) = line.strip_prefix('[').map(|l| l.trim_end_matches(',')) else {
            continue;
        };
        let Some(row) = row.strip_suffix(']') else {
            continue;
        };
        let r: Vec<f64> = row.split(',').map(|v| v.parse().unwrap()).collect();
        assert_eq!(r.len(), 9, "{line}");
        let (m, p, n) = seen.last_mut().expect("a table first");
        *n += 1;
        let (m, p) = (*m, *p);
        let t = r[0];
        let pos = tables::position(m, t, p);
        let score = tables::result(m, &pos, p);
        let got = [
            f64::from(pos.level),
            f64::from(pos.shuttle),
            f64::from(pos.total),
            pos.shuttle_start,
            pos.next_at,
            f64::from(u8::from(pos.done)),
            f64::from(score.level),
            f64::from(score.shuttle),
        ];
        assert!(
            got[..] == r[1..],
            "{m} m, progression {p}, at {t} s: the port gives {got:?}, lib.js {:?}. If \
             lib.js's tables changed, run node tests/fixtures/beeplog/make.js and port the \
             change to src/tables.rs.",
            &r[1..]
        );
    }
    // A row for the start of every shuttle, the end, and past it.
    for (m, p, n) in &seen {
        let all = tables::position(*m, 1e9, *p).total as usize + 2;
        assert_eq!(*n, all, "{m} m, {p}: every shuttle");
    }
    let seen: Vec<(u32, Prog)> = seen.iter().map(|(m, p, _)| (*m, *p)).collect();
    let custom = |a, b| Prog::custom(a, b).unwrap();
    // Custom tables: one of 3 levels and one of 21 with uneven shuttles,
    // on 20 m and on another course.
    let tables: Vec<(u32, tables::Table)> = seen
        .iter()
        .filter_map(|&(m, p)| match p {
            Prog::Table(t) => Some((m, t)),
            _ => None,
        })
        .collect();
    let has = |levels: u32, m20: bool| {
        tables.iter().any(|(m, t)| {
            let n: Vec<u32> = t.iter().map(|(_, n)| n).collect();
            let uneven = levels < 21 || n.windows(2).any(|w| w[1] < w[0]);
            t.levels() == levels && (*m == 20) == m20 && uneven
        })
    };
    for (levels, m20) in [(3, true), (21, true), (21, false)] {
        assert!(
            has(levels, m20),
            "a {levels}-level table, on 20 m {m20}: {tables:?}"
        );
    }
    for want in [
        (20, Prog::STANDARD),
        (15, Prog::STANDARD),
        (18, Prog::STANDARD),
        (20, custom(8.5, 0.25)),
        (15, custom(6.0, 1.0)),
        // 8.5, 9.0, 9.5... (4), by the rule on any course.
        (20, Prog::Preset(4)),
        (15, Prog::Preset(4)),
        (18, Prog::Preset(4)),
        // The UK police test, on 15 m and set to 20 m (the same test).
        (15, Prog::POLICE),
        (20, Prog::POLICE),
    ] {
        assert!(seen.contains(&want), "{want:?} in {seen:?}");
    }
}

/// `tests/fixtures/table-strings.json` (`make.js`, from `lib.js`): every
/// table string the watch takes the phone takes, and every one it refuses
/// the phone refuses, as text and as JSON (canonical form only: `8.50x7`,
/// a trailing `;`, 22 levels, 2.99 or 25.01 km/h, 0 or 100 shuttles...).
/// A valid one prints back to itself and has lib.js's levels exactly:
/// each speed k/100, its shuttles, its seconds a shuttle on 20 and 18 m and
/// when it ends on 20 m. And the table the phone makes of custom speeds at
/// their first edit (`Table::of`) is byte for byte the string lib.js makes
/// of their levels, which the watch's tests check it takes and runs as
/// those same levels; and its levels are the ones the phone showed.
#[test]
fn table_strings_are_taken_or_refused_as_lib_js_does() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/table-strings.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let all: serde_json::Value = serde_json::from_str(&text).unwrap();
    // The numbers are strings, read with str::parse (which rounds
    // correctly), so they compare exactly.
    let num = |v: &serde_json::Value| -> f64 { v.as_str().unwrap().parse().unwrap() };
    let strings = all["strings"].as_array().unwrap();
    let (mut ok, mut bad) = (0, 0);
    for c in strings {
        let s = c["p"].as_str().unwrap();
        let taken = Prog::parse_text(s);
        let json = Prog::from_json(&serde_json::Value::from(s));
        assert_eq!(taken, json, "{s:?}: the same as text and as JSON");
        if c["ok"] != true {
            assert_eq!(taken, None, "{s:?}: lib.js refuses it");
            bad += 1;
            continue;
        }
        ok += 1;
        let p = taken.unwrap_or_else(|| panic!("{s:?}: lib.js takes it"));
        assert_eq!(p.text(), s);
        assert_eq!(p.json_text(), format!("\"{s}\""));
        let levels = c["levels"].as_array().unwrap();
        assert_eq!(tables::levels(p) as usize, levels.len(), "{s}");
        assert_eq!(tables::shuttles(20, p).len(), levels.len(), "{s}");
        for (l, lv) in (1..).zip(levels) {
            let cs = lv[0].as_u64().unwrap() as f64;
            assert_eq!(tables::speed(l, p), cs / 100.0, "{s}: level {l}'s speed");
            let n = lv[1].as_u64().unwrap() as u32;
            assert_eq!(tables::shuttles(20, p)[l as usize - 1], n, "{s}: level {l}");
            assert_eq!(tables::shuttles(18, p)[l as usize - 1], n, "{s}: level {l}");
            assert_eq!(
                tables::shuttle_time(20, l, p),
                num(&lv[2]),
                "{s}: level {l} on 20 m"
            );
            assert_eq!(
                tables::shuttle_time(18, l, p),
                num(&lv[3]),
                "{s}: level {l} on 18 m"
            );
            assert_eq!(
                tables::level_start(20, l + 1, p),
                num(&lv[4]),
                "{s}: level {l}'s end"
            );
        }
    }
    assert!(ok >= 20 && bad >= 60, "{ok} valid, {bad} refused");

    // Alternating levels' strings too.
    let (mut ok, mut bad) = (0, 0);
    let strings = ["alts", "intervals"].map(|k| all[k].as_array().unwrap());
    for c in strings.into_iter().flatten() {
        let s = c["p"].as_str().unwrap();
        let taken = Prog::parse_text(s);
        assert_eq!(taken.is_some(), c["ok"] == true, "{s:?}");
        assert_eq!(taken, Prog::from_json(&serde_json::Value::from(s)), "{s:?}");
        match taken {
            Some(p) => {
                assert_eq!(p.text(), s);
                ok += 1;
            }
            None => bad += 1,
        }
    }
    assert!(ok >= 7 && bad >= 30, "{ok} valid, {bad} refused");

    let made = all["made"].as_array().unwrap();
    assert!(made.len() >= 6);
    for c in made {
        let m = c["m"].as_u64().unwrap() as u32;
        let from = c["from"].as_array().unwrap();
        let (start, inc) = (from[0].as_f64().unwrap(), from[1].as_f64().unwrap());
        let custom = Prog::custom(start, inc).unwrap();
        let want = c["p"].as_str().unwrap();
        let t = tables::Table::of(m, custom);
        assert_eq!(
            t.text(),
            want,
            "{m} m, {start} +{inc}: the first edit's table"
        );
        // The levels the phone showed (as many as are 25 km/h or less),
        // each the same speed and shuttles.
        let shown = tables::shuttles(m, custom);
        assert!(t.levels() >= 1 && t.levels() as usize <= shown.len());
        for l in 1..=t.levels() {
            assert_eq!(t.speed(l), tables::speed(l, custom), "{want}: level {l}");
            assert_eq!(t.shuttles(l), shown[l as usize - 1], "{want}: level {l}");
            assert_eq!(
                tables::level_start(m, l + 1, Prog::Table(t)),
                tables::level_start(m, l + 1, custom),
                "{want}: level {l} ends when it did"
            );
        }
        if t.levels() < 21 {
            assert!(
                tables::speed(t.levels() + 1, custom) > 25.0,
                "{want}: only levels past 25 kmh left out"
            );
        }
    }
}
