//! The plugin's `config.toml`. An environment variable `SOULSHALE_TRIM__<KEY>`
//! (`SOULSHALE_TRIM__KEEP_DAYS`; hosting panels set them, as for the server's `trim.*` settings
//! before) wins over the key of `config.toml`.

use soulshale_plugin::Config;

use crate::text::Look;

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

/// The environment variable of a key (`keep-days`: `SOULSHALE_TRIM__KEEP_DAYS`).
fn env(key: &str) -> Option<String> {
    let name = format!(
        "SOULSHALE_TRIM__{}",
        key.to_ascii_uppercase()
            .replace('-', "_")
            .replace('.', "__")
    );
    std::env::var(name).ok().map(|v| v.trim().to_owned())
}

/// A whole number of the configuration within `0..=max`, else `default` (with a warning).
fn int(config: Config, key: &str, max: u32, default: u32) -> u32 {
    let value = match env(key) {
        Some(v) => v.parse::<i64>().map_err(|_| ()),
        None => config.int(key).map_err(|_| ()),
    };
    match value {
        Ok(v) if (0..=i64::from(max)).contains(&v) => u32::try_from(v).unwrap_or(default),
        Ok(_) => {
            soulshale_plugin::warn!("{key} is not within 0 to {max}, using {default}");
            default
        }
        Err(()) => default,
    }
}

/// The configuration of `config.toml` and the environment.
pub(crate) fn resolve(config: Config) -> TrimConfig {
    let d = TrimConfig::default();
    let backup_first = match env("backup-first").as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => config.bool_or("backup-first", d.backup_first),
    };
    TrimConfig {
        max_inhabited_seconds: int(
            config,
            "max-inhabited-seconds",
            MAX_INHABITED_SECONDS,
            d.max_inhabited_seconds,
        ),
        protect_radius: int(config, "protect-radius", 32, d.protect_radius),
        spawn_radius: int(config, "spawn-radius", 64, d.spawn_radius),
        keep_days: int(config, "keep-days", 3650, d.keep_days),
        backup_first,
    }
}

/// `[chat]`: the name in front of the plugin's messages and their colours.
pub(crate) fn look(config: Config) -> Look {
    let d = Look::default();
    let text =
        |key: &str, default: String| env(key).unwrap_or_else(|| config.string_or(key, &default));
    let color = |key: &str, default: String| {
        let given = text(key, default.clone()).to_ascii_lowercase();
        if is_color(&given) {
            return given;
        }
        soulshale_plugin::warn!("{key} is no colour, using {default}");
        default
    };
    Look {
        name: text("chat.name", d.name),
        accent: color("chat.accent", d.accent),
        marks: color("chat.marks", d.marks),
        text: color("chat.text", d.text),
        values: color("chat.values", d.values),
        errors: color("chat.errors", d.errors),
    }
}

/// A colour name of the game or `#rrggbb`.
fn is_color(text: &str) -> bool {
    const NAMES: [&str; 16] = [
        "black",
        "dark_blue",
        "dark_green",
        "dark_aqua",
        "dark_red",
        "dark_purple",
        "gold",
        "gray",
        "dark_gray",
        "blue",
        "green",
        "aqua",
        "red",
        "light_purple",
        "yellow",
        "white",
    ];
    NAMES.contains(&text)
        || text
            .strip_prefix('#')
            .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}
