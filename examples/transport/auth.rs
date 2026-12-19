//! NIP-42 checks use the same event validator as ordinary delivery.
use super::{dataset, socket::Result};
use binostr::{validation, NostrEvent};

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after Unix epoch")
        .as_secs() as i64
}
pub fn event(url: &str, challenge: &str) -> NostrEvent {
    dataset::signed(
        dataset::SEED,
        u64::MAX,
        22242,
        String::new(),
        vec![
            vec!["relay".into(), url.into()],
            vec!["challenge".into(), challenge.into()],
        ],
        now(),
    )
}
pub fn check(event: &NostrEvent, url: &str, challenge: &str, now: i64) -> Result<()> {
    validation::validate(event, &Default::default())?;
    if event.kind != 22242 || event.created_at.abs_diff(now) > 600 {
        return Err("invalid AUTH kind or time".into());
    }
    for (key, expected) in [("relay", url), ("challenge", challenge)] {
        let tags: Vec<_> = event
            .tags
            .iter()
            .filter(|tag| tag.first().is_some_and(|v| v == key))
            .collect();
        if tags.len() != 1 || tags[0].get(1).is_none_or(|v| v != expected) {
            return Err("AUTH relay/challenge mismatch".into());
        }
    }
    Ok(())
}

pub struct Transcript {
    pub challenge: String,
    pub url: String,
    pub event: NostrEvent,
    pub duration_ns: u128,
}
impl Transcript {
    pub fn into_json(self) -> serde_json::Value {
        serde_json::json!({"challenge": self.challenge, "url": self.url,
            "event": binostr::event::NostrEventJson::from(&self.event), "duration_ns": self.duration_ns})
    }
}
