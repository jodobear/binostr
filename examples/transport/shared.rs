//! One store owner. Bounded notifications fail visibly on slow consumers.
use super::{session::Store, socket::Result};
use binostr::{protocol::Filter, NostrEvent};
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, OwnedSemaphorePermit, Semaphore};

pub struct Notice {
    pub sequence: u64,
    pub event: NostrEvent,
    _bytes: OwnedSemaphorePermit,
}
struct State {
    store: Store,
    sequence: u64,
}
pub struct Shared {
    state: Mutex<State>,
    events: broadcast::Sender<Arc<Notice>>,
    bytes: Arc<Semaphore>,
}
impl Shared {
    pub fn summary(&self) -> super::dataset::SetSummary {
        self.state.lock().unwrap().store.summary()
    }
    pub fn new(store: Store) -> Self {
        Self {
            state: Mutex::new(State { store, sequence: 0 }),
            events: broadcast::channel(64).0,
            bytes: Arc::new(Semaphore::new(64 << 20)),
        }
    }
    pub fn subscribe(&self) -> broadcast::Receiver<Arc<Notice>> {
        self.events.subscribe()
    }
    pub fn publish(&self, event: NostrEvent) -> Result<bool> {
        let mut state = self.state.lock().unwrap();
        // Receiver creation precedes its snapshot lock; this check cannot miss a later live event.
        let permit = if self.events.receiver_count() > 0 {
            let charge: u32 = Store::charge(&event).try_into()?;
            Some(
                self.bytes
                    .clone()
                    .try_acquire_many_owned(charge)
                    .map_err(|_| "notification byte capacity exceeded")?,
            )
        } else {
            None
        };
        let fresh = state.store.insert(event.clone())?;
        if fresh {
            state.sequence += 1;
            if let Some(permit) = permit {
                let _ = self.events.send(Arc::new(Notice {
                    sequence: state.sequence,
                    event,
                    _bytes: permit,
                }));
            }
        }
        Ok(fresh)
    }
    pub fn snapshot(&self, filters: &[Filter]) -> (Vec<NostrEvent>, u64) {
        let state = self.state.lock().unwrap();
        (state.store.select(filters), state.sequence)
    }
}
