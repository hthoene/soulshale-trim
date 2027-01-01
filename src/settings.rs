//! The plugin's `config.toml`.

use crate::options::Options;
use crate::text::{ACCENT, ERROR, Look, MARKS, TEXT, VALUE};

/// The highest limit of `max-inhabited-seconds` and of a single trim.
pub(crate) const MAX_INHABITED_SECONDS: u32 = 3600;

/// The configured rules of trims.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrimConfig {
    /// Chunks players spent more seconds near are kept.
    pub(crate) max_inhabited_seconds: u32,
    /// Chunks kept around places of players.
    pub(crate) protect_radius: u32,
    /// Chunks kept around the world spawn.
    pub(crate) spawn_radius: u32,
    /// Days a finished trim stays in the undo store; 0 = until `purge`.
    pub(crate) keep_days: u32,
    /// A named backup before a world's first trim when backups are set up.
    pub(crate) backup_first: bool,
}

impl Default for TrimConfig {
    fn default() -> TrimConfig {
        TrimConfig {
            max_inhabited_seconds: 10,
            protect_radius: 4,
            spawn_radius: 16,
            keep_days: 14,
            backup_first: true,
        }
    }
}

/// The configuration of `config.toml` and the environment.
pub(crate) fn resolve(options: &mut Options) -> TrimConfig {
    let d = TrimConfig::default();
    let mut int = |key, max: u32, default: u32| {
        u32::try_from(options.whole(key, (0, max.into()), default.into())).unwrap_or(default)
    };
    TrimConfig {
        max_inhabited_seconds: int(
            "max-inhabited-seconds",
            MAX_INHABITED_SECONDS,
            d.max_inhabited_seconds,
        ),
        protect_radius: int("protect-radius", 32, d.protect_radius),
        spawn_radius: int("spawn-radius", 64, d.spawn_radius),
        keep_days: int("keep-days", 3650, d.keep_days),
        backup_first: options.switch("backup-first", d.backup_first),
    }
}

/// `[chat]`: the name in front of the plugin's messages and their colours.
pub(crate) fn look(options: &mut Options) -> Look {
    Look {
        name: options.text("chat.name", 32, "Trim"),
        accent: options.color("chat.accent", ACCENT),
        marks: options.color("chat.marks", MARKS),
        text: options.color("chat.text", TEXT),
        values: options.color("chat.values", VALUE),
        errors: options.color("chat.errors", ERROR),
    }
}
