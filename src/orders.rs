//! The orders of tools: what a function for AI agents began and how it ended, for the caller that
//! asks. What still runs is known from its job.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long the end of an order is kept.
const KEEP: Duration = Duration::from_mins(10);
/// The most orders kept.
const MAX_KEPT: usize = 256;

/// An order as [`Orders::get`] knows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Open,
    /// It worked, with the result in words.
    Done(String),
    /// It did not work or was stopped: why.
    Failed(String),
}

#[derive(Debug)]
struct Order {
    number: u64,
    stage: Stage,
    changed: Instant,
}

#[derive(Debug)]
pub(crate) struct Orders {
    /// The start of the plugin, so that no id comes again after a restart.
    epoch: u128,
    next: AtomicU64,
    known: Mutex<Vec<Order>>,
}

impl Default for Orders {
    fn default() -> Orders {
        let epoch = SystemTime::now().duration_since(UNIX_EPOCH);
        Orders {
            epoch: epoch.map_or(0, |d| d.as_millis()),
            next: AtomicU64::new(1),
            known: Mutex::default(),
        }
    }
}

impl Orders {
    fn known(&self) -> std::sync::MutexGuard<'_, Vec<Order>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A new order; its number.
    pub(crate) fn open(&self) -> u64 {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let mut known = self.known();
        known.retain(|o| o.stage == Stage::Open || o.changed.elapsed() < KEEP);
        if known.len() >= MAX_KEPT
            && let Some(oldest) = known.iter().position(|o| o.stage != Stage::Open)
        {
            known.remove(oldest);
        }
        known.push(Order {
            number,
            stage: Stage::Open,
            changed: Instant::now(),
        });
        number
    }

    /// Ends an order, unless it has ended.
    pub(crate) fn end(&self, number: u64, stage: Stage) {
        let mut known = self.known();
        let open = known
            .iter_mut()
            .find(|o| o.number == number && o.stage == Stage::Open);
        if let Some(order) = open {
            order.stage = stage;
            order.changed = Instant::now();
        }
    }

    /// Forgets an order that did not begin.
    pub(crate) fn forget(&self, number: u64) {
        self.known().retain(|o| o.number != number);
    }

    /// The id callers know an order by.
    pub(crate) fn id(&self, number: u64) -> String {
        format!("{:x}-{number}", self.epoch)
    }

    /// The order with this id.
    pub(crate) fn get(&self, id: &str) -> Option<(u64, Stage)> {
        let known = self.known();
        let order = known.iter().find(|o| self.id(o.number) == id)?;
        Some((order.number, order.stage.clone()))
    }
}
