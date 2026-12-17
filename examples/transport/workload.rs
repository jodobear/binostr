//! Explicit finite workload inputs. Setup never enters transport timers.
use super::{dataset, session::Store, socket::Result};
use binostr::{protocol::Filter, NostrEvent};

pub struct Case {
    pub name: String,
    pub events: Vec<NostrEvent>,
    pub filters: Vec<Filter>,
    pub auth: bool,
    pub overlap: Option<usize>,
    pub raw: bool,
}
impl Case {
    pub fn new(name: &str, count: usize) -> Result<Self> {
        if count > 50_000 {
            return Err("event count exceeds 50000".into());
        }
        let mut case = Self {
            name: name.into(),
            events: dataset::generate(count, dataset::SEED),
            filters: vec![Filter::default()],
            auth: name == "auth_count",
            overlap: None,
            raw: false,
        };
        let fields: Vec<_> = name.split(':').collect();
        match fields.as_slice() {
            ["publish_fetch" | "auth_count"] => {}
            ["sync", overlap, payload] => {
                let overlap: usize = overlap.parse()?;
                if overlap > 100 || !matches!(*payload, "hex" | "raw") {
                    return Err("sync requires overlap 0..100 and hex/raw".into());
                }
                case.overlap = Some(overlap);
                case.raw = *payload == "raw";
                case.events = case
                    .events
                    .iter()
                    .enumerate()
                    .map(|(index, event)| {
                        dataset::signed(
                            dataset::SEED,
                            index as u64,
                            1,
                            event.content.clone(),
                            event.tags.clone(),
                            dataset::EPOCH,
                        )
                    })
                    .collect();
            }
            ["kind", kind] => {
                let kind: u16 = kind.parse()?;
                if !matches!(kind, 0 | 1 | 3 | 7 | 10002 | 30023) {
                    return Err("kind fixture unavailable".into());
                }
                case.events = case
                    .events
                    .iter()
                    .enumerate()
                    .map(|(index, event)| {
                        dataset::signed(
                            dataset::SEED,
                            index as u64,
                            kind,
                            if kind == 0 {
                                format!("{{\"name\":\"user-{index}\"}}")
                            } else if kind == 3 {
                                String::new()
                            } else if kind == 7 {
                                "+".into()
                            } else {
                                event.content.clone()
                            },
                            if kind == 30023 {
                                vec![vec!["d".into(), format!("article-{index}")]]
                            } else {
                                event.tags.clone()
                            },
                            event.created_at,
                        )
                    })
                    .collect();
            }
            ["filters", size] => {
                let size: usize = size.parse()?;
                if !matches!(size, 1 | 64 | 1024) {
                    return Err("filter size must be 1, 64 or 1024".into());
                }
                let mut ids: Vec<_> = case.events.iter().take(size).map(|e| e.id_hex()).collect();
                while ids.len() < size {
                    ids.push(format!("{:064x}", ids.len()));
                }
                case.filters = vec![Filter {
                    ids: Some(ids),
                    ..Default::default()
                }];
            }
            _ => return Err("unknown or unavailable workload".into()),
        }
        Ok(case)
    }
    pub fn initial(&self, relay: bool) -> Result<Store> {
        let mut store = Store::default();
        if let Some(percent) = self.overlap {
            let shared = self.events.len() * percent / 100;
            let split = shared + (self.events.len() - shared).div_ceil(2);
            for (index, event) in self.events.iter().enumerate() {
                if index < shared || (relay && index >= split) || (!relay && index < split) {
                    store.insert(event.clone())?;
                }
            }
        }
        Ok(store)
    }
}
