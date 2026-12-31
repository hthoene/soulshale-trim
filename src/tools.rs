//! Functions for plugins that connect AI agents: `soulshale-trim:tools`. They do what `/trim` does,
//! through the same functions of [`jobs`]; work in the background is an order ([`crate::orders`]).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::abi::WorldHandle;
use soulshale_plugin::calls::Data;
use soulshale_plugin::calls::tools::{Bound, Follow, OrderState, Reply, Tool, ToolCall};
use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, data};

use crate::TrimPlugin;
use crate::jobs::{self, CONFIRM_WINDOW, Job, Kind, Planned, Refusal, Shared, Source};
use crate::orders::Stage;
use crate::plan::RunState;
use crate::settings::MAX_INHABITED_SECONDS;
use crate::text::Line;

/// The most trims of the undo stores `get_status` lists.
const MAX_STORED: usize = 50;

const GUIDE: &str = "The plugin saves disk space by removing chunks players only passed by; the \
    server makes them again from the seed when somebody comes back. First scan_world, which \
    removes nothing, then show the person what would go, then confirm_trim within 30 minutes. \
    confirm_trim, continue_trim, undo_trim and purge_undo can say beforehand what they would do. \
    undo_trim puts removed chunks back until purge_undo or the days of keep_days are over. Advise \
    a backup before the first trim. One trim, scan or undo runs per world. Commands with a slash in \
    an answer are for people; use the functions.";

/// The fields of a request about a world.
fn world_input() -> Data {
    data!({
        "type": "object",
        "properties": data!({ "world": world() }),
        "required": data!(["world"]),
    })
}

fn world() -> Data {
    data!({
        "type": "string", "format": "world",
        "description": "The dimension, for example minecraft:overworld.",
    })
}

/// Offers them.
pub(crate) fn offer(load: &mut Load<TrimPlugin, Concurrent>) -> Result<()> {
    let scan = data!({
        "type": "object",
        "properties": data!({
            "world": world(),
            "inhabited_seconds": data!({
                "type": "integer", "minimum": 0, "maximum": MAX_INHABITED_SECONDS,
                "description": "Chunks players spent more seconds near are kept. Without it the \
                                setting max_inhabited_seconds counts.",
            }),
        }),
        "required": data!(["world"]),
    });
    load.offer_tools()
        .guide(GUIDE)
        .tool(
            Tool::read(
                "get_status",
                "Tells which scans, trims and undos run and how far they are, which plans wait for \
                 confirm_trim, and which trims are in the undo store, newest first.",
            )
            // As `/trim`, which is for operators.
            .private(),
            |this, _ctx, _call| Ok(Reply::done(status(&this.shared))),
        )
        .tool(
            Tool::read(
                "get_settings",
                "Tells which chunks a trim keeps and how many days it can be undone (keep_days, \
                 0 = until purge_undo). Radii are in chunks. They are changed in config.toml.",
            ),
            |this, _ctx, _call| Ok(Reply::done(settings(&this.shared))),
        )
        .tool(
            Tool::change(
                "scan_world",
                "Looks which chunks of a world a trim would remove and how much space that frees. \
                 Removes nothing. Its plan waits 30 minutes for confirm_trim and replaces an \
                 earlier plan of the world.",
            )
            .gives_orders()
            .heeds([Bound::Blocks])
            .input(scan),
            |this, _ctx, call| {
                let seconds: Option<u32> = call.get("inhabited_seconds")?;
                if seconds.is_some_and(|s| s > MAX_INHABITED_SECONDS) {
                    let text = format!("inhabited_seconds is from 0 to {MAX_INHABITED_SECONDS}.");
                    return Ok(Reply::refused("limit", text));
                }
                order(this, call, |shared, (w, d), source| {
                    jobs::start_scan(shared, (w, &d), seconds, source)
                })
            },
        )
        .tool(
            Tool::danger(
                "confirm_trim",
                "Removes the chunks of the plan scan_world made for this world. They stay in the \
                 undo store for the days of keep_days. When the plan has unread_player_files, \
                 the homes of that many players are not protected: ask first. A chunk that was made again meanwhile \
                 cannot be put back.",
            )
            .gives_orders()
            .undo()
            .preview()
            .input(world_input()),
            |this, _ctx, call| {
                if call.preview() {
                    return would(this, call, would_trim);
                }
                order(this, call, |shared, (_, d), source| {
                    jobs::confirm(shared, &d, source)
                })
            },
        )
        .tool(
            Tool::change(
                "pause_trim",
                "Pauses the trim or undo that runs in a world.",
            )
            .undo()
            .heeds([Bound::Blocks])
            .input(world_input()),
            |this, _ctx, call| at_once(this, call, |shared, d| jobs::pause(shared, Some(d), true)),
        )
        .tool(
            Tool::danger(
                "continue_trim",
                "Continues the paused trim or undo of a world: a trim removes the rest of its chunks.",
            )
            .undo()
            .preview()
            .input(world_input()),
            |this, _ctx, call| {
                if call.preview() {
                    return would(this, call, would_continue);
                }
                at_once(this, call, |shared, d| jobs::pause(shared, Some(d), false))
            },
        )
        .tool(
            Tool::change(
                "cancel_trim",
                "Stops the scan, trim or undo of a world and drops its plan. Chunks removed so far \
                 stay in the undo store; undo_trim puts them back.",
            )
            .heeds([Bound::Blocks])
            .input(world_input()),
            |this, _ctx, call| at_once(this, call, |shared, d| jobs::cancel(shared, Some(d))),
        )
        .tool(
            Tool::danger(
                "undo_trim",
                "Puts the chunks of the newest trim of a world back, where nothing was made again \
                 meanwhile.",
            )
            .gives_orders()
            .preview()
            .input(world_input()),
            |this, _ctx, call| {
                if call.preview() {
                    return would(this, call, would_undo);
                }
                order(this, call, |shared, (w, d), source| {
                    jobs::undo(shared, (w, &d), source)
                })
            },
        )
        .tool(
            Tool::danger(
                "purge_undo",
                "Deletes all undo stores of a world for good, which frees their disk space. After \
                 that none of its trims can be undone.",
            )
            .gives_orders()
            .preview()
            .input(world_input()),
            |this, _ctx, call| {
                if call.preview() {
                    return would(this, call, would_purge);
                }
                order(this, call, |shared, world, source| {
                    jobs::purge(shared, vec![world], source)
                })
            },
        )
        .orders(|this, _ctx, follow| Ok(follow_order(&this.shared, follow)))
        .later_on(Owner::Background)
        .register()?;
    Ok(())
}

fn refused(refusal: &Refusal) -> Reply {
    Reply::refused(refusal.reason, refusal.line.plain())
}

/// Begins work on the world of the call.
fn order(
    this: &TrimPlugin,
    call: &ToolCall<'_>,
    begin: impl FnOnce(&Arc<Shared>, (WorldHandle, String), Source) -> Result<Line, Refusal>,
) -> Result<Reply> {
    let shared = &this.shared;
    let world = match jobs::world(shared, &call.get::<String>("world")?) {
        Ok(world) => world,
        Err(refusal) => return Ok(refused(&refusal)),
    };
    let number = shared.orders.open();
    Ok(match begin(shared, world, Source::Order(number)) {
        Ok(_) => Reply::order(shared.orders.id(number)),
        Err(refusal) => {
            shared.orders.forget(number);
            refused(&refusal)
        }
    })
}

/// Says what a function would do to the world of the call.
fn would(
    this: &TrimPlugin,
    call: &ToolCall<'_>,
    say: impl FnOnce(&Shared, (WorldHandle, &str)) -> Result<Data, Refusal>,
) -> Result<Reply> {
    let shared = &this.shared;
    let said =
        jobs::world(shared, &call.get::<String>("world")?).and_then(|(w, d)| say(shared, (w, &d)));
    Ok(match said {
        Ok(would) => Reply::done(data!({ "preview": true, "would": would })),
        Err(refusal) => refused(&refusal),
    })
}

fn would_trim(shared: &Shared, (_, dimension): (WorldHandle, &str)) -> Result<Data, Refusal> {
    let (plan, backup) = jobs::would_confirm(shared, dimension, plan)?;
    Ok(data!({ "trim": plan, "backup_first": backup }))
}

fn would_continue(shared: &Shared, (_, dimension): (WorldHandle, &str)) -> Result<Data, Refusal> {
    let job = shared.of(dimension);
    let job = job.filter(|job| job.control.paused.load(Ordering::Relaxed));
    let job = job.ok_or_else(jobs::nothing_runs)?;
    Ok(data!({ "continue": running(&job) }))
}

fn would_undo(shared: &Shared, world: (WorldHandle, &str)) -> Result<Data, Refusal> {
    let (run, state) = jobs::would_undo(shared, world)?;
    Ok(data!({ "put_back": stored(world.1, &run.id, &state, run.bytes) }))
}

fn would_purge(shared: &Shared, world: (WorldHandle, &str)) -> Result<Data, Refusal> {
    let runs = jobs::would_purge(shared, world)?;
    Ok(data!({
        "delete_undo_stores": int(runs.len() as u64),
        "bytes_to_free": int(runs.iter().map(|run| run.bytes).sum()),
    }))
}

/// Does something to the jobs of the world of the call.
fn at_once(
    this: &TrimPlugin,
    call: &ToolCall<'_>,
    act: impl FnOnce(&Shared, &str) -> Result<(usize, Line), Refusal>,
) -> Result<Reply> {
    let done = jobs::world(&this.shared, &call.get::<String>("world")?)
        .and_then(|(_, dimension)| act(&this.shared, &dimension));
    Ok(match done {
        Ok((_, line)) => Reply::done(data!({ "result": line.plain() })),
        Err(refusal) => refused(&refusal),
    })
}

fn follow_order(shared: &Shared, follow: &Follow<'_>) -> OrderState {
    let number = match shared.orders.get(&follow.id) {
        None => return OrderState::unknown(),
        Some((_, Stage::Done(result))) => return OrderState::done(data!({ "result": result })),
        Some((_, Stage::Failed(why))) => return OrderState::failed(why),
        Some((number, Stage::Open)) => number,
    };
    let jobs = shared.list();
    let job = jobs
        .iter()
        .find(|j| matches!(j.source, Source::Order(n) if n == number));
    if follow.cancel
        && let Some(job) = job
    {
        job.cancel();
    }
    OrderState::running(
        job.map(|job| share(job.permille())),
        job.map(|job| jobs::progress_line(job).plain()),
    )
}

/// Thousandths as a share from 0 to 1.
fn share(permille: u64) -> f64 {
    f64::from(u32::try_from(permille).unwrap_or(1000)) / 1000.0
}

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// A scan, trim or undo that runs.
fn running(job: &Job) -> Data {
    data!({
        "world": &job.dimension,
        "doing": match job.kind {
            Kind::Scan => "scan",
            Kind::Trim => "trim",
            Kind::Undo => "undo",
        },
        "share": share(job.permille()),
        "paused": job.control.paused.load(Ordering::Relaxed),
        "text": jobs::progress_line(job).plain(),
    })
}

/// A plan that waits for `confirm_trim`.
fn plan(p: &Planned) -> Data {
    let kept = p.plan.kept.iter();
    data!({
        "world": &p.plan.dimension,
        "chunks_to_remove": int(p.plan.chunks()),
        "chunks_scanned": int(p.plan.scanned),
        "bytes_to_free": int(p.plan.bytes()),
        "chunks_kept": kept
            .map(|(why, n)| data!({ "why": why.text(), "chunks": int(*n) }))
            .collect::<Vec<_>>(),
        "unread_player_files": int(p.plan.unread_players),
        "seconds_to_confirm": int(CONFIRM_WINDOW.saturating_sub(p.at.elapsed()).as_secs()),
    })
}

/// A trim of the undo store.
fn stored(world: &str, id: &str, s: &RunState, size: u64) -> Data {
    data!({
        "world": world,
        "id": id,
        "state": &s.state,
        "chunks_removed": int(s.removed),
        "bytes_freed": int(s.freed),
        "bytes_stored": int(size),
    })
}

/// What `/trim status` shows.
fn status(shared: &Shared) -> Data {
    let running = shared.list().into_iter().map(|job| running(&job));
    let plans = shared.plans(plan);
    let all = jobs::stored(shared);
    let count = int(all.len() as u64);
    let all = all
        .into_iter()
        .take(MAX_STORED)
        .map(|(world, id, s, size)| stored(&world, &id, &s, size));
    data!({
        "running": running.collect::<Vec<_>>(),
        "plans": plans,
        "undo_store": all.collect::<Vec<_>>(),
        "undo_store_count": count,
    })
}

fn settings(shared: &Shared) -> Data {
    let c = &shared.config;
    data!({
        "max_inhabited_seconds": c.max_inhabited_seconds,
        "protect_radius": c.protect_radius,
        "spawn_radius": c.spawn_radius,
        "keep_days": c.keep_days,
        "backup_first": c.backup_first,
    })
}
