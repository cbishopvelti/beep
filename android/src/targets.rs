//! Targets: the points of a test the Test page's rings name, where each is
//! reached, with a bell and a word as the test completes it. Each is a
//! level, the shuttles of it completed and a name ("5.4", "Officer"). They
//! are the UK police roles' standards (`crate::police`, with Settings'
//! "Police role levels on the rings" on) and the runner's own, added in the
//! Levels pop-up (`crate::ui::levels`: a level's row opens to its targets,
//! where one can be added, changed or deleted). The runner's own are the
//! phone's alone, in `test.json` as `"targets"`, and go with any test, at
//! the same level and shuttle of its table, as the police roles' do.

use serde_json::{Value, json};

/// The most of the runner's own targets kept.
pub const MAX: usize = 50;
/// The longest a target's name is, in characters.
pub const NAME_MAX: usize = 30;
/// The highest level a target can be on (a table's most).
pub const MAX_LEVEL: u32 = 99;
/// The most shuttles into a level a target can be.
pub const MAX_SHUTTLE: u32 = 99;

/// One of the runner's own targets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    /// The level, 1 up.
    pub level: u32,
    /// The shuttles of it completed, 1 up.
    pub shuttle: u32,
    /// What the rings call it.
    pub name: String,
}

impl Target {
    /// A target, `None` when it isn't one: a level or shuttle out of
    /// range, or a name with nothing in it (kept trimmed, and cut to
    /// [`NAME_MAX`] characters).
    pub fn new(level: u32, shuttle: u32, name: &str) -> Option<Target> {
        let name = clean_name(name);
        ((1..=MAX_LEVEL).contains(&level)
            && (1..=MAX_SHUTTLE).contains(&shuttle)
            && !name.is_empty())
        .then_some(Target {
            level,
            shuttle,
            name,
        })
    }

    /// "5.4"
    pub fn score(&self) -> String {
        format!("{}.{}", self.level, self.shuttle)
    }

    /// Its form in `test.json`: `[level, shuttle, "name"]`.
    pub fn json(&self) -> Value {
        json!([self.level, self.shuttle, self.name])
    }

    /// One read from `test.json`, `None` when it isn't one.
    pub fn from_json(v: &Value) -> Option<Target> {
        let a = v.as_array()?;
        let n = |i: usize| a.get(i)?.as_u64().and_then(|n| u32::try_from(n).ok());
        Target::new(n(0)?, n(1)?, a.get(2)?.as_str()?)
    }
}

/// `name` as a target keeps it: on one line, trimmed, at most
/// [`NAME_MAX`] characters.
pub fn clean_name(name: &str) -> String {
    let one_line: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    one_line
        .trim()
        .chars()
        .take(NAME_MAX)
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// The runner's own targets as `test.json` has them: those that are
/// targets, in order ([`sorted`]), at most [`MAX`].
pub fn from_json(v: Option<&Value>) -> Vec<Target> {
    let list = v
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Target::from_json).collect())
        .unwrap_or_default();
    sorted(list)
}

/// Their form in `test.json`.
pub fn json(targets: &[Target]) -> Value {
    Value::Array(targets.iter().map(Target::json).collect())
}

/// `targets` in the order of their level and shuttle (those at the same
/// one in the order they were added), at most [`MAX`].
pub fn sorted(mut targets: Vec<Target>) -> Vec<Target> {
    targets.sort_by_key(|t| (t.level, t.shuttle));
    targets.truncate(MAX);
    targets
}

/// Where a target comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A police role's standard (`crate::police::ROLES`).
    Police,
    /// The runner's own, this one of them.
    Own(usize),
}

/// A target of either kind, by itself, for the Levels pop-up's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub level: u32,
    pub shuttle: u32,
    pub name: String,
    pub source: Source,
}

/// Every target on `level`, in order of their shuttles (police roles'
/// first where they share one): the police roles' with `roles` on, and
/// the runner's own `own`.
pub fn on_level(level: u32, roles: bool, own: &[Target]) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    if roles {
        out.extend(
            crate::police::ROLES
                .iter()
                .filter(|r| r.level == level)
                .map(|r| Item {
                    level,
                    shuttle: r.shuttle,
                    name: r.short.to_string(),
                    source: Source::Police,
                }),
        );
    }
    out.extend(
        own.iter()
            .enumerate()
            .filter(|(_, t)| t.level == level)
            .map(|(i, t)| Item {
                level,
                shuttle: t.shuttle,
                name: t.name.clone(),
                source: Source::Own(i),
            }),
    );
    out.sort_by_key(|t| t.shuttle);
    out
}

/// How many targets are on `level`.
pub fn count(level: u32, roles: bool, own: &[Target]) -> usize {
    let police = if roles {
        crate::police::ROLES
            .iter()
            .filter(|r| r.level == level)
            .count()
    } else {
        0
    };
    police + own.iter().filter(|t| t.level == level).count()
}

/// A point of the test on the rings: its level, the shuttles of it
/// completed, and the names of the targets there, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub level: u32,
    pub shuttle: u32,
    pub names: Vec<String>,
}

impl Label {
    /// The names, joined with ", " ("Dog handler, Mounted").
    pub fn text(&self) -> String {
        self.names.join(", ")
    }
}

/// Every point of the test with a target on it, in order, those that
/// share one made one label: the police roles' with `roles` on (before the
/// runner's own at the same point), and the runner's own `own`.
pub fn labels(roles: bool, own: &[Target]) -> Vec<Label> {
    let mut all: Vec<(u32, u32, String)> = Vec::new();
    if roles {
        all.extend(
            crate::police::ROLES
                .iter()
                .map(|r| (r.level, r.shuttle, r.short.to_string())),
        );
    }
    all.extend(own.iter().map(|t| (t.level, t.shuttle, t.name.clone())));
    // Stable: the police roles stay first, in their order, at a point
    // they share with the runner's own.
    all.sort_by_key(|(l, s, _)| (*l, *s));
    let mut out: Vec<Label> = Vec::new();
    for (level, shuttle, name) in all {
        match out.last_mut() {
            Some(l) if (l.level, l.shuttle) == (level, shuttle) => l.names.push(name),
            _ => out.push(Label {
                level,
                shuttle,
                names: vec![name],
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(level: u32, shuttle: u32, name: &str) -> Target {
        Target::new(level, shuttle, name).unwrap()
    }

    #[test]
    fn a_target_needs_a_name_and_a_place() {
        assert_eq!(t(9, 5, "  My best  ").name, "My best");
        assert!(Target::new(0, 1, "x").is_none());
        assert!(Target::new(1, 0, "x").is_none());
        assert!(Target::new(1, 1, "   ").is_none());
        assert!(Target::new(100, 1, "x").is_none());
        assert_eq!(t(1, 1, "a\nb").name, "a b");
        let long = "x".repeat(40);
        assert_eq!(t(1, 1, &long).name.chars().count(), NAME_MAX);
        assert_eq!(t(9, 5, "PB").score(), "9.5");
    }

    #[test]
    fn they_go_to_json_and_back() {
        let list = vec![t(9, 5, "PB"), t(5, 2, "Warm, up")];
        let back = from_json(Some(&json(&list)));
        assert_eq!(back, sorted(list));
        assert_eq!(back[0].name, "Warm, up");
        // What isn't a target is left out.
        let v = serde_json::json!([
            [1, 1, "a"],
            [0, 1, "b"],
            "c",
            [2, 3],
            [3, 4, ""],
            [4, 5, "d"]
        ]);
        let got: Vec<String> = from_json(Some(&v)).into_iter().map(|t| t.name).collect();
        assert_eq!(got, ["a", "d"]);
        assert!(from_json(None).is_empty());
        assert!(from_json(Some(&serde_json::json!({"a": 1}))).is_empty());
        let many: Vec<Target> = (0..80).map(|i| t(1 + i % 20, 1, "x")).collect();
        assert_eq!(from_json(Some(&json(&many))).len(), MAX);
    }

    #[test]
    fn labels_join_the_police_roles_and_the_runners_own() {
        assert!(labels(false, &[]).is_empty());
        let police: Vec<String> = labels(true, &[]).iter().map(Label::text).collect();
        assert_eq!(police.len(), 10);
        assert_eq!(police[0], "Officer, Marine unit, CBRN, Method of entry");
        let own = [t(5, 4, "Me"), t(2, 3, "Warm up"), t(9, 4, "PB")];
        let l = labels(true, &own);
        assert_eq!(l.len(), 11);
        assert_eq!(
            (l[0].level, l[0].shuttle, l[0].text()),
            (2, 3, "Warm up".into())
        );
        assert_eq!(
            l[1].text(),
            "Officer, Marine unit, CBRN, Method of entry, Me"
        );
        assert!(l.iter().any(|l| l.text() == "ARV, PB"));
        let mine = labels(false, &own);
        assert_eq!(mine.len(), 3);
        assert_eq!(mine[1].names, ["Me"]);
    }

    #[test]
    fn a_level_lists_its_targets() {
        let own = [t(5, 2, "Mine"), t(6, 1, "Other")];
        let five = on_level(5, true, &own);
        let names: Vec<&str> = five.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Mine",
                "Officer",
                "Marine unit",
                "CBRN",
                "Method of entry",
                "Dog handler",
                "Mounted",
                "Cyclist"
            ]
        );
        assert_eq!(five[0].source, Source::Own(0));
        assert_eq!(five[1].source, Source::Police);
        assert_eq!(count(5, true, &own), 8);
        assert_eq!(count(5, false, &own), 1);
        assert_eq!(on_level(6, false, &own)[0].source, Source::Own(1));
        assert!(on_level(1, true, &own).is_empty());
    }
}
