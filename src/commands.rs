//! `/trim`: `start` scans and shows the plan, `confirm` trims, `status` shows the progress with
//! clicks to pause, continue and cancel and the trims that can be undone; `undo` and `purge`
//! act on the undo store.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use soulshale_plugin::abi::WorldHandle;
use soulshale_plugin::{
    ArgType, Command, Concurrent, Ctx, Error, Invocation, Result, Sender, Text,
};

use crate::TrimPlugin;
use crate::jobs::{self, Kind, Shared, Source, short};
use crate::plan::{Plan, Settings, state};
use crate::text::{self, Line, t, value};

/// Trims of the undo store `status` lists.
const STORED_SHOWN: usize = 5;

/// What a subcommand does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Status,
    Start,
    Confirm,
    Pause,
    Continue,
    Cancel,
    Undo,
    Purge,
}

type Node = Command<TrimPlugin, Concurrent>;

fn exec(node: Node, op: Op) -> Node {
    node.executes(
        move |this: &TrimPlugin, _ctx: &Ctx<'_>, inv: &Invocation<'_>| run(&this.shared, op, inv),
    )
}

fn world_arg() -> Node {
    Command::argument("world", ArgType::Identifier).suggests(
        |_this: &TrimPlugin, _ctx: &Ctx<'_>, _req| {
            Ok(jobs::worlds().into_iter().map(|(_, d)| d).collect())
        },
    )
}

/// The command tree: operators (level 4) only.
pub(crate) fn tree() -> Node {
    let control = |name: &str, op: Op| exec(Command::literal(name), op).then(exec(world_arg(), op));
    let inhabited = || {
        Command::literal("inhabited").then(exec(
            Command::argument(
                "seconds",
                ArgType::Integer {
                    min: Some(0),
                    max: Some(3600),
                },
            ),
            Op::Start,
        ))
    };
    exec(Command::literal("trim").requires_level(4), Op::Status)
        .then(exec(Command::literal("status"), Op::Status))
        .then(
            exec(Command::literal("start"), Op::Start)
                .then(inhabited())
                .then(exec(world_arg(), Op::Start).then(inhabited())),
        )
        .then(control("confirm", Op::Confirm))
        .then(control("pause", Op::Pause))
        .then(control("continue", Op::Continue))
        .then(control("resume", Op::Continue))
        .then(control("cancel", Op::Cancel))
        .then(control("undo", Op::Undo))
        .then(control("purge", Op::Purge))
}

/// `overworld` as `minecraft:overworld`.
fn full(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

/// The world named in the command, if one is; the refusal when there is none of that name.
fn given(inv: &Invocation<'_>) -> Result<Option<(WorldHandle, String)>, Line> {
    let Some(name) = inv.string("world") else {
        return Ok(None);
    };
    let name = full(name);
    jobs::worlds()
        .into_iter()
        .find(|(_, d)| *d == name)
        .map(Some)
        .ok_or_else(|| {
            text::error(t(
                "no_world",
                "There is no world %s.",
                vec![text::faulty(name)],
            ))
        })
}

/// The sender's world, else the overworld.
fn own(inv: &Invocation<'_>) -> Result<(WorldHandle, String)> {
    let worlds = jobs::worlds();
    let sender = inv.world();
    worlds
        .iter()
        .find(|(w, _)| sender.is_some_and(|s| s.index == w.index && s.generation == w.generation))
        .or_else(|| worlds.iter().find(|(_, d)| d == "minecraft:overworld"))
        .or_else(|| worlds.first())
        .cloned()
        .ok_or_else(|| Error::msg("No world is loaded."))
}

/// Answers in the plugin's name; the console gets the same text without colours.
fn reply(shared: &Shared, inv: &Invocation<'_>, lines: &[Line]) -> Result<()> {
    for line in shared.look.answer(lines) {
        match inv.sender() {
            Sender::Console => inv.reply(&Text::plain(line.plain())),
            _ => inv.reply(&Text::json(line.json())),
        }?;
    }
    Ok(())
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Runs a subcommand.
fn run(shared: &Arc<Shared>, op: Op, inv: &Invocation<'_>) -> Result<i32> {
    let source = match inv.sender() {
        Sender::Player(uuid) => Source::Player(uuid),
        _ => Source::Log,
    };
    let given = match given(inv) {
        Ok(given) => given,
        Err(refusal) => {
            reply(shared, inv, &[refusal])?;
            return Ok(0);
        }
    };
    let world = || given.clone().map_or_else(|| own(inv), Ok);
    let none = || text::text(t("none", "No trim is running.", vec![]));
    let line = match op {
        Op::Status => {
            reply(shared, inv, &status_lines(shared))?;
            return Ok(1);
        }
        Op::Start => {
            let seconds = inv.int("seconds").and_then(|s| u32::try_from(s).ok());
            let (w, d) = world()?;
            jobs::start_scan(shared, (w, &d), seconds, source)
        }
        Op::Confirm => {
            // Without a world: the only one with a plan, else the sender's.
            let planned = shared.planned();
            let dimension = match (&given, planned.as_slice()) {
                (None, [only]) => only.clone(),
                _ => world()?.1,
            };
            jobs::confirm(shared, &dimension, source)
        }
        Op::Undo => {
            let (w, d) = world()?;
            jobs::undo(shared, (w, &d), source)
        }
        Op::Purge => {
            let worlds = match &given {
                Some(w) => vec![w.clone()],
                None => jobs::worlds(),
            };
            jobs::purge(shared, worlds, source)
        }
        Op::Pause | Op::Continue => {
            let pause = op == Op::Pause;
            let n = shared.set_paused(given.as_ref().map(|(_, d)| d.as_str()), pause);
            let line = match (n, pause) {
                (0, _) => none(),
                (_, true) => {
                    text::text(t("paused", "Paused %s trims.", vec![value(n.to_string())]))
                }
                (_, false) => text::text(t(
                    "resumed",
                    "Continued %s trims.",
                    vec![value(n.to_string())],
                )),
            };
            reply(shared, inv, &[line])?;
            return Ok(count(n));
        }
        Op::Cancel => {
            let n = shared.cancel(given.as_ref().map(|(_, d)| d.as_str()));
            let line = if n == 0 {
                none()
            } else {
                text::text(t(
                    "cancelling",
                    "Cancelling %s trims after the region in progress, removed chunks stay in \
                     the undo store.",
                    vec![value(n.to_string())],
                ))
            };
            reply(shared, inv, &[line])?;
            return Ok(count(n));
        }
    };
    reply(shared, inv, &[line])?;
    Ok(1)
}

/// The running jobs with what can be done with them, the plans waiting for `confirm` and the
/// newest trims of the undo store.
pub(crate) fn status_lines(shared: &Shared) -> Vec<Line> {
    let mut lines = vec![text::title(t("title", "Status", vec![]))];
    let list = shared.list();
    if list.is_empty() {
        lines.push(text::text(t("none", "No trim is running.", vec![])));
    }
    for job in &list {
        lines.push(jobs::progress_line(job));
        if job.kind != Kind::Scan {
            let toggle = if job.control.paused.load(Ordering::Relaxed) {
                "continue"
            } else {
                "pause"
            };
            lines.push(text::joined([toggle, "cancel"].map(|act| {
                text::action(act, &format!("/trim {act} {}", job.dimension))
            })));
        }
    }
    for dimension in shared.planned() {
        lines.push(text::joined([
            text::text(t(
                "waits",
                "%s waits for the confirmation",
                vec![value(short(&dimension))],
            )),
            text::action("confirm", &format!("/trim confirm {dimension}")),
        ]));
    }
    let stored = jobs::stored(shared);
    if !stored.is_empty() {
        lines.push(text::title(t("stored", "Undo store", vec![])));
    }
    for (dimension, id, s, size) in stored.into_iter().take(STORED_SHOWN) {
        let mut parts = vec![
            value(format!("{} {id}", short(&dimension))),
            text::text(Line::text(s.state.clone())),
            text::text(t(
                "stored.removed",
                "%s chunks removed",
                vec![value(text::number(s.removed))],
            )),
            text::text(t(
                "stored.freed",
                "%s freed",
                vec![value(text::bytes(s.freed))],
            )),
            text::text(t(
                "stored.size",
                "%s stored",
                vec![value(text::bytes(size))],
            )),
        ];
        if s.state != state::UNDONE {
            parts.push(text::action("undo", &format!("/trim undo {dimension}")));
        }
        lines.push(text::joined(parts));
    }
    lines
}

/// What `start` shows: chunks, area and disk space to free, what stays and why, the biggest
/// areas (a click fills in the teleport), how to confirm.
pub(crate) fn preview(plan: &Plan, settings: &Settings) -> Vec<Line> {
    let dimension = short(&plan.dimension).to_owned();
    let chunks = plan.chunks();
    let kept: u64 = plan.kept.iter().map(|(_, n)| n).sum();
    let mut lines = vec![
        text::title(t("preview", "Trim of %s", vec![value(dimension)])),
        text::field(
            t("preview.chunks", "Chunks to remove", vec![]),
            t(
                "preview.of",
                "%s of %s",
                vec![
                    value(text::number(chunks)),
                    value(text::number(plan.scanned)),
                ],
            ),
        )
        .hover(Line::text(format!(
            "Players spent at most {} seconds near them, and they hold nothing of players",
            settings.max_inhabited_ticks / 20
        ))),
        text::field(t("preview.area", "Area", vec![]), value(text::area(chunks))),
        text::field(
            t("preview.disk", "Disk space freed", vec![]),
            value(format!("about {}", text::bytes(plan.bytes()))),
        )
        .hover(Line::text(
            "The undo store takes about as much until it expires or is purged",
        )),
        text::field(t("preview.kept", "Kept", vec![]), value(text::number(kept))),
    ];
    for (why, n) in &plan.kept {
        lines.push(text::field(Line::text(why.text()), value(text::number(*n))));
    }
    let biggest = plan.biggest(5);
    if !biggest.is_empty() {
        lines.push(text::title(t("preview.biggest", "Biggest areas", vec![])));
    }
    for region in biggest {
        let (x, z) = (region.region.0 * 512 + 256, region.region.1 * 512 + 256);
        let command = format!("/execute in {} run tp @s {x} ~ {z}", plan.dimension);
        lines.push(text::joined([
            text::fill(
                Line::text(format!("{x} {z}")),
                &command,
                Line::text("Click to fill in the teleport there"),
            ),
            text::text(t(
                "preview.region",
                "%s chunks to remove",
                vec![value(text::number(region.chunks.len() as u64))],
            )),
        ]));
    }
    if chunks == 0 {
        lines.push(text::text(t(
            "preview.nothing",
            "There is nothing to trim.",
            vec![],
        )));
        return lines;
    }
    let confirm = format!("/trim confirm {}", plan.dimension);
    lines.push(text::text(t(
        "preview.confirm",
        "Type %s within 30 minutes to trim it.",
        vec![text::command(&confirm)],
    )));
    lines.push(text::text(t(
        "preview.undo",
        "%s puts removed chunks back.",
        vec![text::command("/trim undo")],
    )));
    lines
}
