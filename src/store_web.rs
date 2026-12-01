//! The cache in the web app.
//!
//! The desktop app keeps a SQLite copy of everything it has read (`store.rs`).
//! The browser has no SQLite, so here the events, the replayed state and the
//! record of read files live in memory, with the same interface. The events
//! themselves are kept between visits by the web layer (`crate::web`), and the
//! few small values under `meta` (which requests the user has seen) in the
//! browser's local storage.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use uuid::Uuid;

use crate::i18n::t;
use crate::ops::Op;
use crate::replay::{sort_ops, Outcome, State};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}: {0}", t("Fel i den lokala cachen", "Local cache error"))]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeenState {
    /// Read (or a duplicate of an event already read).
    Ok,
    /// Could not be parsed yet, try again next round.
    Retry,
    /// Could not be parsed after the maximum number of attempts.
    Corrupt,
    /// Complete but invalid file.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub state: SeenState,
    pub attempts: u32,
    pub error: String,
}

impl Seen {
    pub fn ok() -> Self {
        Seen {
            state: SeenState::Ok,
            attempts: 0,
            error: String::new(),
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct IngestReport {
    pub added: usize,
    pub duplicates: usize,
    pub full_replay: bool,
    pub flipped: Vec<Uuid>,
}

pub struct Store {
    ops: Vec<Arc<Op>>,
    ids: HashSet<Uuid>,
    state: State,
    seen: HashMap<String, Seen>,
    meta: RefCell<HashMap<String, String>>,
    /// Whether `meta` is kept in the browser's local storage.
    persistent: bool,
}

const META_PREFIX: &str = "simq-meta:";

impl Store {
    fn empty(persistent: bool) -> Store {
        Store {
            ops: Vec::new(),
            ids: HashSet::new(),
            state: State::default(),
            seen: HashMap::new(),
            meta: RefCell::new(HashMap::new()),
            persistent,
        }
    }

    /// The path is ignored: there is one cache per browser.
    pub fn open(_path: &Path) -> Result<Store, StoreError> {
        Ok(Self::empty(true))
    }

    pub fn open_or_recreate(path: &Path) -> Result<Store, StoreError> {
        Self::open(path)
    }

    pub fn open_in_memory() -> Result<Store, StoreError> {
        Ok(Self::empty(false))
    }

    /// Replays the events from the start.
    pub fn reload(&mut self) -> Result<(), StoreError> {
        sort_ops(&mut self.ops);
        self.state = State::replay_all(&self.ops);
        Ok(())
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn ops(&self) -> &[Arc<Op>] {
        &self.ops
    }

    pub fn seen(&self) -> &HashMap<String, Seen> {
        &self.seen
    }

    /// Takes in new events. The same rules as the desktop cache: duplicates
    /// are ignored, events that sort last are applied one by one, otherwise the
    /// whole log is replayed.
    pub fn ingest(&mut self, incoming: Vec<Op>) -> Result<IngestReport, StoreError> {
        let mut report = IngestReport::default();
        let mut fresh: Vec<Arc<Op>> = Vec::new();
        let mut batch_ids = HashSet::new();
        for op in incoming {
            if self.ids.contains(&op.op_id) || !batch_ids.insert(op.op_id) {
                report.duplicates += 1;
            } else {
                fresh.push(Arc::new(op));
            }
        }
        if fresh.is_empty() {
            return Ok(report);
        }
        sort_ops(&mut fresh);
        let needs_full = match (self.ops.last(), fresh.first()) {
            (Some(last), Some(first)) => first.key() < last.key(),
            _ => false,
        };
        for op in &fresh {
            self.ids.insert(op.op_id);
        }
        if needs_full {
            self.ops.extend(fresh.iter().cloned());
            sort_ops(&mut self.ops);
            let old = std::mem::take(&mut self.state);
            self.state = State::replay_all(&self.ops);
            for op in &self.ops {
                let was_applied = matches!(old.outcomes.get(&op.op_id), Some(Outcome::Applied));
                let now_rejected = matches!(
                    self.state.outcomes.get(&op.op_id),
                    Some(Outcome::Rejected { .. })
                );
                if was_applied && now_rejected {
                    report.flipped.push(op.op_id);
                }
            }
            report.full_replay = true;
        } else {
            for op in &fresh {
                self.state.apply(op);
                self.ops.push(Arc::clone(op));
            }
        }
        report.added = fresh.len();
        Ok(report)
    }

    pub fn mark_seen(&mut self, updates: Vec<(String, Seen)>) -> Result<(), StoreError> {
        self.seen.extend(updates);
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), StoreError> {
        self.ops.clear();
        self.ids.clear();
        self.seen.clear();
        self.state = State::default();
        Ok(())
    }

    pub fn meta_get(&self, key: &str) -> Result<Option<String>, StoreError> {
        if let Some(value) = self.meta.borrow().get(key) {
            return Ok(Some(value.clone()));
        }
        if self.persistent {
            return Ok(crate::web::storage::get(&format!("{META_PREFIX}{key}")));
        }
        Ok(None)
    }

    pub fn meta_set(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.meta
            .borrow_mut()
            .insert(key.to_string(), value.to_string());
        if self.persistent {
            crate::web::storage::set(&format!("{META_PREFIX}{key}"), value);
        }
        Ok(())
    }

    /// The desktop cache compares its tables with this; here there are none.
    pub fn derived_dump(&self) -> Result<Vec<String>, StoreError> {
        Ok(Vec::new())
    }
}
