use crate::lodestone::{Availability, Region, World};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct WorldFeed {
    pub regions: Vec<Region>,
    pub selected: usize,
    pub attempt: Option<Instant>,
    pub loading: bool,
    pub failed: bool,
    checked: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Status {
    pub availability: Availability,
    pub minutes: u64,
    pub last_known: bool,
}

impl WorldFeed {
    /// Whether to ask again. While the player is busy in the game, that can wait until
    /// they look at the launcher.
    pub fn refresh_due(&self, playing: bool) -> bool {
        !playing
            && !self.loading
            && self
                .attempt
                .is_some_and(|at| at.elapsed() >= Duration::from_secs(180))
    }

    /// Use the official spelling for character searches when status data is available.
    pub fn canonical_name<'a>(&'a self, input: &'a str) -> &'a str {
        let name = input.trim();
        self.regions
            .iter()
            .flat_map(|region| &region.centers)
            .flat_map(|center| &center.worlds)
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
            .map_or(name, |entry| &entry.name)
    }

    pub fn begin(&mut self, offline: bool) -> bool {
        if offline || self.loading {
            return false;
        }
        self.loading = true;
        self.attempt = Some(Instant::now());
        true
    }

    pub fn finish(&mut self, result: Result<Vec<Region>, String>, now: Instant) {
        self.loading = false;
        self.failed = result.is_err();
        if let Ok(regions) = result {
            let selected = self.regions.get(self.selected).map(|region| &region.name);
            self.selected = regions
                .iter()
                .position(|region| Some(&region.name) == selected)
                .unwrap_or(0);
            self.regions = regions;
            self.checked = Some(now);
        }
    }

    pub fn find(&self, name: &str) -> Option<(usize, &World)> {
        self.regions.iter().enumerate().find_map(|(index, region)| {
            let world = region
                .centers
                .iter()
                .flat_map(|center| &center.worlds)
                .find(|world| world.name == name)?;
            Some((index, world))
        })
    }

    pub fn age_minutes(&self, now: Instant) -> Option<u64> {
        Some(now.saturating_duration_since(self.checked?).as_secs() / 60)
    }

    pub fn status(&self, name: &str, offline: bool, now: Instant) -> Option<Status> {
        let availability = self.find(name)?.1.availability;
        if availability == Availability::Unknown {
            return None;
        }
        Some(Status {
            availability,
            minutes: self.age_minutes(now)?,
            last_known: self.failed || offline,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lodestone::DataCenter;

    fn regions(availability: Availability) -> Vec<Region> {
        vec![
            Region {
                name: "Europe".into(),
                centers: vec![],
            },
            Region {
                name: "North America".into(),
                centers: vec![DataCenter {
                    name: "Aether".into(),
                    worlds: vec![World {
                        name: "Siren".into(),
                        availability,
                        classification: None,
                        character_creation: None,
                    }],
                }],
            },
        ]
    }

    #[test]
    fn the_status_is_not_fetched_while_the_player_is_in_the_game() {
        let mut feed = WorldFeed::default();
        assert!(!feed.refresh_due(false));
        // The clock can start with the computer.
        let Some(earlier) = Instant::now().checked_sub(Duration::from_secs(181)) else {
            return;
        };
        feed.attempt = Some(earlier);
        assert!(feed.refresh_due(false) && !feed.refresh_due(true));
        assert!(feed.begin(false) && !feed.refresh_due(false));
    }

    #[test]
    fn failed_refresh_preserves_status_and_original_check_time_until_recovery() {
        let mut feed = WorldFeed::default();
        let now = Instant::now();
        let later = now + Duration::from_secs(245);
        assert!(feed.begin(false));
        assert!(!feed.begin(false));
        feed.finish(Ok(regions(Availability::Online)), now);
        assert_eq!(feed.find("Siren").unwrap().0, 1);
        assert_eq!(feed.canonical_name(" sirEN "), "Siren");
        assert_eq!(feed.canonical_name(" Other "), "Other");
        assert_eq!(
            feed.status("Siren", false, now),
            Some(Status {
                availability: Availability::Online,
                minutes: 0,
                last_known: false,
            })
        );
        assert!(feed.begin(false));
        feed.finish(Err("offline".into()), later);
        assert_eq!(
            feed.status("Siren", false, later),
            Some(Status {
                availability: Availability::Online,
                minutes: 4,
                last_known: true,
            })
        );
        assert!(feed.begin(false));
        assert!(feed.status("Siren", false, later).unwrap().last_known);
        feed.finish(Ok(regions(Availability::Maintenance)), later);
        assert_eq!(
            feed.status("Siren", false, later),
            Some(Status {
                availability: Availability::Maintenance,
                minutes: 0,
                last_known: false,
            })
        );
    }

    #[test]
    fn offline_skips_fetch_and_missing_or_unknown_world_never_infers_a_status() {
        let mut feed = WorldFeed::default();
        let now = Instant::now();
        assert!(!feed.begin(true));
        assert!(feed.attempt.is_none());
        assert_eq!(feed.status("Siren", true, now), None);
        feed.finish(Err("feed unavailable".into()), now);
        assert_eq!(feed.status("Siren", false, now), None);
        feed.finish(Ok(regions(Availability::PartialMaintenance)), now);
        assert_eq!(feed.status("Other", false, now), None);
        assert!(feed.status("Siren", true, now).unwrap().last_known);
        feed.finish(Ok(regions(Availability::Unknown)), now);
        assert_eq!(feed.status("Siren", false, now), None);
    }
}
