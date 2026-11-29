//! The UK police roles' fitness standards on the 15 m test
//! ([`crate::tables::Prog::POLICE`]): the level and the shuttles of it each
//! role needs completed ("5.4": level 5, 4 shuttles of it), as the College
//! of Policing recommends them in its job-related fitness standards
//! (<https://www.college.police.uk/support-forces/health-safety-welfare/job-related-fitness-standards>).
//! The Test page names them on its rings, where each is reached, when
//! Settings' "Police role levels on the rings" is on (`crate::ui::ring_text`),
//! green once achieved, and the phone rings a bell as the test completes
//! each (`crate::run::Cue::Role`).
//!
//! They were gathered as well as they could be without the College's page
//! itself (it couldn't be opened when this was written): 5.4 (every
//! officer, for personal safety training), 5.7 (dog handlers, the mounted
//! branch), 5.8, 6.3, 7.6, 9.4 and 10.5 were confirmed from secondary
//! sources; the others (the marine unit, CBRN and method of entry at 5.4,
//! air support at 6.4, divers at 6.8, the marine unit's tactical skills at
//! 7.2) are from the College's table as remembered, and are to be checked
//! against it.

/// A role and its standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Role {
    /// The level, 1 up.
    pub level: u32,
    /// The shuttles of that level completed.
    pub shuttle: u32,
    /// What the rings call it.
    pub short: &'static str,
    /// Its full name.
    pub name: &'static str,
}

const fn role(level: u32, shuttle: u32, short: &'static str, name: &'static str) -> Role {
    Role {
        level,
        shuttle,
        short,
        name,
    }
}

/// The roles, in the order of their standards (and the College's order
/// among those that share one).
pub const ROLES: [Role; 14] = [
    role(5, 4, "Officer", "Every officer (personal safety training)"),
    role(5, 4, "Marine unit", "Marine police unit"),
    role(5, 4, "CBRN", "CBRN"),
    role(5, 4, "Method of entry", "Method of entry"),
    role(5, 7, "Dog handler", "Dog handler"),
    role(5, 7, "Mounted", "Mounted branch"),
    role(5, 8, "Cyclist", "Police cyclist"),
    role(6, 3, "PSU", "Police support unit"),
    role(6, 4, "Air support", "Air support"),
    role(6, 8, "Diver", "Police divers"),
    role(
        7,
        2,
        "Marine tactical",
        "Marine police unit, tactical skills",
    ),
    role(7, 6, "AFO", "Authorised firearms officer"),
    role(9, 4, "ARV", "Armed response vehicle"),
    role(10, 5, "DI AFO", "Dynamic intervention AFO"),
];

/// A standard on the rings: its level, the shuttles of it completed, and
/// the roles that need it, their short names joined with ", "
/// ("Dog handler, Mounted").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub level: u32,
    pub shuttle: u32,
    pub text: String,
}

/// The standards on the test, a label each (roles that share one make one
/// label), in order: ten of them.
pub fn labels() -> Vec<Label> {
    let mut out: Vec<Label> = Vec::new();
    for r in &ROLES {
        match out.last_mut() {
            Some(l) if (l.level, l.shuttle) == (r.level, r.shuttle) => {
                l.text.push_str(", ");
                l.text.push_str(r.short);
            }
            _ => out.push(Label {
                level: r.level,
                shuttle: r.shuttle,
                text: r.short.to_string(),
            }),
        }
    }
    out
}

/// The standards on `level`, in order (none for most levels).
pub fn level_labels(level: u32) -> Vec<Label> {
    labels().into_iter().filter(|l| l.level == level).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::{self, Prog};

    #[test]
    fn the_roles_make_ten_labels_in_order() {
        let got: Vec<(u32, u32, String)> = labels()
            .into_iter()
            .map(|l| (l.level, l.shuttle, l.text))
            .collect();
        let want = [
            (5, 4, "Officer, Marine unit, CBRN, Method of entry"),
            (5, 7, "Dog handler, Mounted"),
            (5, 8, "Cyclist"),
            (6, 3, "PSU"),
            (6, 4, "Air support"),
            (6, 8, "Diver"),
            (7, 2, "Marine tactical"),
            (7, 6, "AFO"),
            (9, 4, "ARV"),
            (10, 5, "DI AFO"),
        ]
        .map(|(l, s, t)| (l, s, t.to_string()));
        assert_eq!(got, want);
        assert_eq!(level_labels(5).len(), 3);
        assert_eq!(level_labels(6).len(), 3);
        assert!(level_labels(1).is_empty() && level_labels(8).is_empty());
        assert_eq!(level_labels(10)[0].text, "DI AFO");
    }

    #[test]
    fn every_standard_is_on_the_police_test() {
        // The officers' standard is the one the tables name.
        assert_eq!((ROLES[0].level, ROLES[0].shuttle), tables::POLICE_STANDARD);
        let shuttles = tables::shuttles(tables::POLICE_COURSE, Prog::POLICE);
        for r in &ROLES {
            let n = shuttles[r.level as usize - 1];
            // Never at a level's last shuttle, so a label on the level's
            // ring never starts at twelve o'clock.
            assert!(r.shuttle >= 1 && r.shuttle < n, "{r:?} of {n}");
        }
        assert!(
            ROLES
                .windows(2)
                .all(|w| (w[0].level, w[0].shuttle) <= (w[1].level, w[1].shuttle))
        );
    }
}
