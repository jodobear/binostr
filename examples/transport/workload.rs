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
    pub clients: usize,
    pub reconnect: bool,
    pub publish_window: usize,
    pub offered_rate: u64,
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
            clients: 0,
            reconnect: name == "reconnect",
            publish_window: 1,
            offered_rate: 100,
        };
        let fields: Vec<_> = name.split(':').collect();
        match fields.as_slice() {
            ["publish_fetch" | "auth_count"] => {}
            ["reconnect"] | ["reconnect", "live" | "idle"] => {
                case.auth = true;
                case.reconnect = true;
            }
            ["reconnect", "sync"] | ["reconnect", "sync", "raw"] => {
                let mut sync = Self::new(
                    if name.ends_with(":raw") {
                        "sync:50:raw"
                    } else {
                        "sync:50:hex"
                    },
                    count,
                )?;
                sync.name = name.into();
                sync.auth = true;
                sync.reconnect = true;
                return Ok(sync);
            }
            ["live", clients] | ["live", clients, _] => {
                case.clients = clients.parse()?;
                if let Some(rate) = fields.get(2) {
                    case.offered_rate = rate.parse()?;
                }
                if case.offered_rate == 0 || case.offered_rate > 100_000 {
                    return Err("offered rate must be 1..100000 events/s".into());
                }
                if !matches!(case.clients, 1 | 16 | 64) || count == 0 {
                    return Err("live requires 1/16/64 clients and nonempty dataset".into());
                }
                case.events = case
                    .events
                    .iter()
                    .enumerate()
                    .map(|(index, event)| {
                        let mut tags = event.tags.clone();
                        tags.push(vec![
                            "t".into(),
                            if index % 2 == 0 {
                                "benchmark-even".into()
                            } else {
                                "benchmark-odd".into()
                            },
                        ]);
                        dataset::signed(
                            dataset::SEED,
                            index as u64,
                            1,
                            event.content.clone(),
                            tags,
                            event.created_at,
                        )
                    })
                    .collect();
            }
            ["bulk"] | ["bulk", _] => {
                if let Some(size) = fields.get(1) {
                    if size.parse::<usize>()? != count {
                        return Err("bulk case count differs from manifest".into());
                    }
                }
                case.publish_window = 32;
            }
            ["mixed"] => {
                case.auth = true;
                case.publish_window = 8;
                let mut dms = super::encrypted::generate(count.div_ceil(12), false)?.into_iter();
                let mut gifts = super::encrypted::generate(count.div_ceil(12), true)?.into_iter();
                case.events = case
                    .events
                    .iter()
                    .enumerate()
                    .map(|(index, event)| {
                        let kind = [1, 1, 1, 7, 3, 0, 10002, 30023, 1, 4, 1, 1059][index % 12];
                        match kind {
                            4 => dms.next().expect("sized DM pool"),
                            1059 => gifts.next().expect("sized gift pool"),
                            1 => ordinary(
                                event,
                                if index % 5 < 3 {
                                    index % 8
                                } else {
                                    8 + index % 56
                                },
                                kind,
                            ),
                            _ => ordinary(event, index, kind),
                        }
                    })
                    .collect();
            }
            ["sync", overlap, payload] => {
                let overlap: usize = if *overlap == "empty" {
                    case.events.clear();
                    0
                } else {
                    overlap.parse()?
                };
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
                if kind == 4 || kind == 1059 {
                    case.events = super::encrypted::generate(count, kind == 1059)?;
                    return Ok(case);
                }
                if !matches!(kind, 0 | 1 | 3 | 7 | 10002 | 30023) {
                    return Err("kind fixture unavailable".into());
                }
                case.events = case
                    .events
                    .iter()
                    .enumerate()
                    .map(|(index, event)| ordinary(event, index, kind))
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
                let mut authors: Vec<_> = case
                    .events
                    .iter()
                    .take(size)
                    .map(|e| e.pubkey_hex())
                    .collect();
                while authors.len() < size {
                    authors.push(format!("{:064x}", authors.len()));
                }
                let values = (0..size)
                    .map(|index| {
                        if index == 0 {
                            "benchmark".into()
                        } else {
                            format!("tag-{index}")
                        }
                    })
                    .collect();
                case.filters = vec![
                    Filter {
                        ids: Some(ids),
                        authors: Some(authors),
                        tags: [("#t".into(), values)].into(),
                        ..Default::default()
                    },
                    Filter {
                        kinds: Some(vec![1]),
                        since: Some(dataset::EPOCH + count as i64 / 2),
                        until: Some(dataset::EPOCH + count.saturating_sub(1) as i64),
                        limit: Some(2),
                        ..Default::default()
                    },
                ];
            }
            _ => return Err("unknown or unavailable workload".into()),
        }
        for event in &case.events {
            binostr::validation::validate(event, &binostr::validation::EventLimits::default())?;
        }
        Ok(case)
    }
    pub fn query_ids(&self) -> std::collections::BTreeSet<[u8; 32]> {
        if let Some(size) = self.name.strip_prefix("filters:") {
            let size: usize = size.parse().expect("validated filter size");
            self.events
                .iter()
                .take(size)
                .map(|event| event.id)
                .chain(
                    self.events
                        .iter()
                        .enumerate()
                        .rev()
                        .filter(|(index, _)| *index >= self.events.len() / 2)
                        .take(2)
                        .map(|(_, event)| event.id),
                )
                .collect()
        } else {
            self.events.iter().map(|event| event.id).collect()
        }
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

fn ordinary(event: &NostrEvent, index: usize, kind: u16) -> NostrEvent {
    let (content, tags) = match kind {
        0 => (
            format!("{{\"name\":\"user-{index}\",\"about\":\"Synthetic benchmark profile\"}}"),
            Vec::new(),
        ),
        3 => (String::new(), vec![vec!["p".into(), event.pubkey_hex()]]),
        7 => (
            "+".into(),
            vec![
                vec!["e".into(), event.id_hex()],
                vec!["p".into(), event.pubkey_hex()],
            ],
        ),
        10002 => (
            String::new(),
            vec![vec!["r".into(), "wss://relay.example.com/".into()]],
        ),
        30023 => (
            format!("# Benchmark article {index}\n\n{}", event.content),
            vec![
                vec!["d".into(), format!("article-{index}")],
                vec!["title".into(), format!("Article {index}")],
            ],
        ),
        _ => (event.content.clone(), event.tags.clone()),
    };
    dataset::signed(
        dataset::SEED,
        index as u64,
        kind,
        content,
        tags,
        event.created_at,
    )
}
