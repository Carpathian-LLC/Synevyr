//! Access levels: the ladder of roles Carpathian offers, which playbook categories each one
//! grants, and where a person stands with each. Everything here is decided from what the
//! daemon holds; asking Carpathian is the account module's work.

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::time::Duration;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use synevyr_protocol::methods::{LevelInfo, LevelStatus};
use tokio::time::Instant;

/// How long entitlements are trusted before the daemon asks Carpathian again, in the
/// background.
pub const ENTITLEMENT_MAX_AGE: Duration = Duration::from_mins(10);

/// How long the levels Carpathian last confirmed stay open while it can't be reached, so being
/// offline never hides what a person holds. Past this, what they gate hides until Carpathian
/// answers again.
pub const OFFLINE_GRACE: Duration = Duration::from_hours(7 * 24);

/// One level, as Carpathian's `GET /levels` describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Level {
    /// The level's id, such as `red-team`.
    pub id: String,
    /// Its name, such as `Red Team`.
    pub name: String,
    /// What it's for.
    #[serde(default)]
    pub description: String,
    /// Its place on the ladder. A higher rank includes every lower one.
    pub rank: u32,
    /// Whether everyone holds it without applying.
    #[serde(default)]
    pub open: bool,
    /// The playbook categories it grants.
    #[serde(default)]
    pub categories: Vec<String>,
}

/// Where Carpathian has an application for one level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decided {
    /// Waiting on Carpathian's staff.
    Pending,
    /// Approved.
    Approved,
    /// Denied, with a reason.
    Denied,
}

/// The person's latest application for one level, as `GET /entitlements` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    /// The level's id.
    pub level: String,
    /// Where the application stands.
    pub status: Decided,
    /// Carpathian's reason for a denial.
    #[serde(default)]
    pub reason: Option<String>,
    /// When an approval ends, in ISO 8601 UTC. `None` when it doesn't.
    #[serde(default)]
    pub expires_at: Option<String>,
}

impl Decision {
    /// Whether this decision holds its level at `now`: Carpathian approved it and it hasn't
    /// ended.
    fn holds(&self, now: Timestamp) -> bool {
        self.status == Decided::Approved && self.ending(now) == Ending::Lasts
    }

    /// Whether the approval still lasts at `now`. An expiry Synevyr can't read counts as
    /// ended, so a malformed one never opens a level.
    fn ending(&self, now: Timestamp) -> Ending {
        let Some(expires_at) = self.expires_at.as_deref() else {
            return Ending::Lasts;
        };
        match expires_at.parse::<Timestamp>() {
            Ok(end) if end > now => Ending::Lasts,
            Ok(end) => Ending::EndedOn(end.strftime("%Y-%m-%d").to_string()),
            Err(_) => Ending::Unreadable,
        }
    }
}

/// Where an approval stands against its expiry.
#[derive(Debug, PartialEq, Eq)]
enum Ending {
    /// It has no expiry, or its expiry is still ahead.
    Lasts,
    /// It ended on this day, written `YYYY-MM-DD` in UTC.
    EndedOn(String),
    /// Synevyr can't read its expiry.
    Unreadable,
}

/// The ladder of levels, lowest rank first, each id, rank and category held once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ladder(Vec<Level>);

impl Ladder {
    /// The ladder Synevyr gates with until Carpathian's own arrives: [`PROPOSED`].
    #[must_use]
    pub fn proposed() -> Self {
        let level = |proposed: &ProposedLevel| Level {
            id: proposed.id.to_owned(),
            name: proposed.name.to_owned(),
            description: proposed.description.to_owned(),
            rank: proposed.rank,
            open: proposed.open,
            categories: proposed.categories.iter().map(|&category| category.to_owned()).collect(),
        };
        Self(PROPOSED.iter().map(level).collect())
    }

    /// `levels` as a ladder, sorted by rank.
    ///
    /// # Errors
    ///
    /// Fails with the rule broken when there are no levels, an id isn't lowercase letters,
    /// digits and hyphens, or an id, a rank or a category appears twice.
    pub fn checked(mut levels: Vec<Level>) -> Result<Self, String> {
        if levels.is_empty() {
            return Err("Carpathian listed no access levels.".into());
        }
        let mut ids = HashSet::new();
        let mut ranks = HashSet::new();
        let mut categories = HashSet::new();
        for level in &levels {
            if !is_id(&level.id) || !ids.insert(level.id.as_str()) {
                return Err(format!("The level id {:?} is repeated or malformed.", level.id));
            }
            if !ranks.insert(level.rank) {
                return Err(format!("Two levels share the rank {}.", level.rank));
            }
            for category in &level.categories {
                if !categories.insert(category_key(category)) {
                    return Err(format!("Two levels grant the category {}.", category.trim()));
                }
            }
        }
        levels.sort_by_key(|level| level.rank);
        Ok(Self(levels))
    }

    /// Every level, lowest rank first.
    #[must_use]
    pub fn levels(&self) -> &[Level] {
        &self.0
    }

    /// The level with id `id`.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Level> {
        self.0.iter().find(|level| level.id == id)
    }

    /// The level a playbook in `category` needs: the lowest-ranked one granting it, or `None`
    /// when no level names it or the one that does is open.
    #[must_use]
    pub fn gate(&self, category: &str) -> Option<&Level> {
        let wanted = category_key(category);
        let granting = |level: &&Level| level.categories.iter().any(|c| category_key(c) == wanted);
        let level = self.0.iter().find(granting);
        level.filter(|level| !level.open)
    }

    /// Whether `decisions` grant `level`: it's open, or Carpathian approved it or a level
    /// ranked above it.
    #[must_use]
    pub fn grants(&self, decisions: &[Decision], level: &Level, now: Timestamp) -> bool {
        level.open || self.held_rank(decisions, now).is_some_and(|held| held >= level.rank)
    }

    /// Every level with the person's status in it at `now`, lowest rank first.
    #[must_use]
    pub fn infos(&self, decisions: &[Decision], now: Timestamp) -> Vec<LevelInfo> {
        let held = self.held_rank(decisions, now);
        self.0.iter().map(|level| level_info(level, decisions, held, now)).collect()
    }

    /// The highest rank an approval still holds at `now`.
    fn held_rank(&self, decisions: &[Decision], now: Timestamp) -> Option<u32> {
        let holding = decisions.iter().filter(|decision| decision.holds(now));
        holding.filter_map(|decision| self.find(&decision.level)).map(|level| level.rank).max()
    }
}

/// Whether entitlements fetched at `fetched` are still trusted at `now`.
#[must_use]
pub fn fresh(fetched: Option<Instant>, now: Instant) -> bool {
    fetched.is_some_and(|fetched| now.saturating_duration_since(fetched) <= ENTITLEMENT_MAX_AGE)
}

/// Whether levels Carpathian confirmed at `confirmed` still hold at `now`: within
/// [`OFFLINE_GRACE`] of it.
#[must_use]
pub fn trusted(confirmed: Option<Timestamp>, now: Timestamp) -> bool {
    confirmed.is_some_and(|at| now.as_second().saturating_sub(at.as_second()) <= grace_seconds())
}

/// When levels Carpathian confirmed at `confirmed` close, in seconds since the Unix epoch, if
/// it can't be reached until then.
#[must_use]
pub fn closes_at(confirmed: Timestamp) -> u64 {
    u64::try_from(confirmed.as_second().saturating_add(grace_seconds())).unwrap_or(0)
}

/// [`OFFLINE_GRACE`] in seconds.
fn grace_seconds() -> i64 {
    i64::try_from(OFFLINE_GRACE.as_secs()).unwrap_or(i64::MAX)
}

/// One level of [`PROPOSED`], as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProposedLevel {
    /// The level's id, such as `red-team`.
    pub id: &'static str,
    /// Its name, such as `Red Team`.
    pub name: &'static str,
    /// Its place on the ladder.
    pub rank: u32,
    /// Whether everyone holds it without applying.
    pub open: bool,
    /// What it's for.
    pub description: &'static str,
    /// The playbook categories it grants.
    pub categories: &'static [&'static str],
}

/// The ladder Synevyr proposes to Carpathian, lowest rank first: Basic for everyone, then
/// Defense Team, then Red Team. The one place that says which level grants each category; the
/// daemon gates with it until Carpathian's own ladder arrives, and the fake Carpathian serves it.
pub const PROPOSED: &[ProposedLevel] = &[
    ProposedLevel {
        id: "basic",
        name: "Basic",
        rank: 0,
        open: true,
        description: "Research, writing and data playbooks, for everyone.",
        categories: &["Research", "Writing", "Data"],
    },
    ProposedLevel {
        id: "defense-team",
        name: "Defense Team",
        rank: 1,
        open: false,
        description: "Defense playbooks, for people who look after systems they're responsible \
                      for.",
        categories: &["Defense"],
    },
    ProposedLevel {
        id: "red-team",
        name: "Red Team",
        rank: 2,
        open: false,
        description: "Security testing playbooks, for testers with written authorization.",
        categories: &["Security Testing"],
    },
];

/// What an ended approval says when Synevyr can't read its expiry.
const UNREADABLE_EXPIRY: &str =
    "Synevyr couldn't read when this access ends, so the level is closed. Apply again to renew it.";

/// `level` with the person's status in it at `now`, given the highest rank they hold.
fn level_info(
    level: &Level,
    decisions: &[Decision],
    held: Option<u32>,
    now: Timestamp,
) -> LevelInfo {
    let own = decisions.iter().find(|decision| decision.level == level.id);
    let (status, reason) = if level.open || held.is_some_and(|held| held > level.rank) {
        (LevelStatus::Included, None)
    } else {
        match own {
            Some(decision @ Decision { status: Decided::Approved, .. }) => {
                match decision.ending(now) {
                    Ending::Lasts => (LevelStatus::Approved, None),
                    Ending::EndedOn(day) => (LevelStatus::Ended, Some(day)),
                    Ending::Unreadable => (LevelStatus::Denied, Some(UNREADABLE_EXPIRY.to_owned())),
                }
            }
            Some(Decision { status: Decided::Pending, .. }) => (LevelStatus::Pending, None),
            Some(Decision { status: Decided::Denied, reason, .. }) => {
                (LevelStatus::Denied, reason.clone())
            }
            None => (LevelStatus::NotRequested, None),
        }
    };
    LevelInfo {
        id: level.id.clone(),
        name: level.name.clone(),
        description: level.description.clone(),
        rank: level.rank,
        open: level.open,
        categories: level.categories.clone(),
        status,
        reason,
    }
}

/// A category as levels are matched by it: trimmed, in lowercase.
fn category_key(category: &str) -> String {
    category.trim().to_lowercase()
}

/// Whether `id` is lowercase ASCII letters, digits and hyphens, and not empty.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
