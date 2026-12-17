use std::collections::{HashMap, VecDeque};

/// Seconds of history kept per key; a key with no requests in this period is dropped.
const HISTORY_SECONDS: usize = 60;
const RATE_WINDOW_SECONDS: usize = 5;

pub struct Row<'a> {
    pub name: &'a str,
    pub rate: f64,
    /// Shown after the name, such as an IP's reverse DNS name.
    pub label: Option<&'a str>,
    /// Details seen with this key in the last `HISTORY_SECONDS`, sorted by name.
    pub details: Vec<&'a str>,
}

struct Entry {
    history: VecDeque<u32>,
    /// Detail -> second it was last seen.
    details: HashMap<String, u64>,
}

/// Requests per key in one-second buckets; the last bucket is the current, still-filling second.
pub struct Traffic {
    second: u64,
    entries: HashMap<String, Entry>,
}

impl Traffic {
    pub fn new() -> Self {
        Traffic { second: 0, entries: HashMap::new() }
    }

    pub fn advance_to(&mut self, second: u64) {
        let steps = (second.saturating_sub(self.second) as usize).min(HISTORY_SECONDS);
        self.second = self.second.max(second);
        let now = self.second;
        for entry in self.entries.values_mut() {
            for _ in 0..steps {
                entry.history.pop_front();
                entry.history.push_back(0);
            }
            entry.details.retain(|_, last_seen| now - *last_seen < HISTORY_SECONDS as u64);
        }
        self.entries.retain(|_, entry| entry.history.iter().any(|&count| count > 0));
    }

    pub fn hit(&mut self, key: String, detail: Option<&str>) {
        let entry = self.entries.entry(key).or_insert_with(|| Entry {
            history: VecDeque::from(vec![0; HISTORY_SECONDS]),
            details: HashMap::new(),
        });
        if let Some(current) = entry.history.back_mut() {
            *current += 1;
        }
        if let Some(detail) = detail {
            entry.details.insert(detail.to_string(), self.second);
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    /// Rows sorted by current rate; `fraction` is how much of the current second has elapsed.
    pub fn snapshot(&self, fraction: f64) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .entries
            .iter()
            .map(|(name, entry)| {
                let recent: u32 = entry.history.iter().rev().take(RATE_WINDOW_SECONDS).sum();
                let mut details: Vec<&str> = entry.details.keys().map(String::as_str).collect();
                details.sort_unstable();
                Row {
                    name,
                    rate: recent as f64 / ((RATE_WINDOW_SECONDS - 1) as f64 + fraction),
                    label: None,
                    details,
                }
            })
            .collect();
        rows.sort_by(|a, b| b.rate.total_cmp(&a.rate).then_with(|| a.name.cmp(b.name)));
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_covers_the_last_seconds_only() {
        let mut traffic = Traffic::new();
        for _ in 0..100 {
            traffic.hit("old.pt".to_string(), None);
        }
        traffic.advance_to(10);
        for _ in 0..10 {
            traffic.hit("new.pt".to_string(), None);
        }
        let rows = traffic.snapshot(1.0);
        assert_eq!(rows[0].name, "new.pt");
        assert_eq!(rows[0].rate, 2.0);
        assert_eq!(rows[1].name, "old.pt");
        assert_eq!(rows[1].rate, 0.0);
    }

    #[test]
    fn idle_keys_are_dropped() {
        let mut traffic = Traffic::new();
        traffic.hit("a.pt".to_string(), None);
        traffic.advance_to(HISTORY_SECONDS as u64);
        assert!(traffic.snapshot(0.0).is_empty());
    }

    #[test]
    fn details_expire_with_the_history() {
        let mut traffic = Traffic::new();
        traffic.hit("1.2.3.4".to_string(), Some("b.pt"));
        traffic.hit("1.2.3.4".to_string(), Some("a.pt"));
        assert_eq!(traffic.snapshot(0.0)[0].details, ["a.pt", "b.pt"]);

        traffic.advance_to(HISTORY_SECONDS as u64 - 1);
        traffic.hit("1.2.3.4".to_string(), Some("c.pt"));
        traffic.advance_to(HISTORY_SECONDS as u64);
        assert_eq!(traffic.snapshot(0.0)[0].details, ["c.pt"]);
    }
}
