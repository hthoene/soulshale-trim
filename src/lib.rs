//! The trim plugin: removes chunks players only passed by to save disk space (`/trim`), with
//! an undo store. They are generated again, the same, when someone comes back.
//!
//! `start` scans a world on a thread of its own and shows what it would remove, what it keeps
//! and why; nothing changes before `confirm`. A confirmed trim runs on its own thread region by
//! region, waits while the ticks are slow, and asks the server to remove the chunks
//! ([`store`]): the server writes them into the undo store (`trim/` in the server folder) first
//! and removes them on the world's owner only where they are not loaded, no player is near and
//! their records are still the ones the scan saw. `undo` puts the chunks back, `purge` and
//! `keep-days` delete the undo store. The first trim of a world waits for a named backup when
//! backups are set up. A trim survives restarts in its `run.json` and goes on with the next
//! start; one runs per world.

mod commands;
mod jobs;
mod options;
mod orders;
mod pages;
mod panel;
mod plan;
mod settings;
mod store;
mod text;
mod tools;
mod work;

#[cfg(test)]
mod agent;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use soulshale_plugin::Owner;
use soulshale_plugin::prelude::*;
use soulshale_plugin::scheduler;
use soulshale_plugin::{Concurrent, ConcurrentPlugin};

use crate::jobs::Shared;

/// Server ticks between two progress reports (log and starter).
const REPORT_TICKS: u64 = 600;

/// Server ticks between two deletions of expired undo stores (a day).
const EXPIRE_TICKS: u64 = 20 * 60 * 60 * 24;

/// The `config.toml` of the first start.
const DEFAULTS: &str = include_str!("../config.toml");

/// The world storage: the server's, or an own one of the tests.
fn storage() -> Arc<dyn store::Store> {
    #[cfg(test)]
    return agent::storage();
    #[cfg(not(test))]
    Arc::new(store::Server)
}

struct TrimPlugin {
    shared: Arc<Shared>,
}

impl ConcurrentPlugin for TrimPlugin {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let config = load.config(DEFAULTS)?;
        let mut options = options::Options::new(config, DEFAULTS);
        let settings = settings::resolve(&mut options);
        let look = settings::look(&mut options);
        let options = Arc::new(options);
        let shared = Arc::new(Shared::new(storage(), settings, look));
        load.command(commands::tree())?;
        // An older server cannot offer them; the plugin works without.
        if let Err(e) = panel::offer(load, &options, &pages::PAGE) {
            soulshale_plugin::warn!("No page for panels: {e}");
        }
        if let Err(e) = tools::offer(load) {
            soulshale_plugin::warn!("No functions for AI agents: {e}");
        }
        Ok(TrimPlugin { shared })
    }

    fn enable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        store::Server::check();
        jobs::expire(&self.shared);
        jobs::resume(&self.shared);
        let shared = Arc::clone(&self.shared);
        scheduler::every(Owner::Background, REPORT_TICKS, REPORT_TICKS, move |_| {
            jobs::report(&shared);
            Ok(())
        })?;
        let shared = Arc::clone(&self.shared);
        scheduler::every(Owner::Background, EXPIRE_TICKS, EXPIRE_TICKS, move |_| {
            jobs::expire(&shared);
            Ok(())
        })?;
        Ok(())
    }

    fn disable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        jobs::stop(&self.shared);
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent TrimPlugin);
