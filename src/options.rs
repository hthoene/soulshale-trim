//! The settings a panel may read and change (`panel.rs`): what `load` reads through [`Options`] is
//! noted with its limits, and a change is checked against the same limits and written to
//! `config.toml`. As a change by hand, it counts after a restart.
//!
//! An environment variable `SOULSHALE_TRIM__<KEY>` (`SOULSHALE_TRIM__KEEP_DAYS`; hosting panels set
//! them, as for the server's `trim.*` settings before) wins over the key of `config.toml`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::sync::{Mutex, MutexGuard, PoisonError};

use soulshale_plugin::calls::Data;
use soulshale_plugin::{Config, Result, data, data_dir, raw};

/// What a setting may be, and what it is when `config.toml` says nothing valid.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    Switch {
        default: bool,
    },
    Whole {
        min: i64,
        max: i64,
        default: i64,
    },
    /// A name of a colour or `#rrggbb`.
    Color {
        default: &'static str,
    },
    Text {
        max: usize,
        default: &'static str,
    },
}

impl Kind {
    /// What `config.toml` or the environment says; `Err` when it is not allowed.
    fn read(self, config: Config, key: &str) -> Result<Data, &'static str> {
        let env = env(key);
        let found = match self {
            Kind::Switch { .. } => match env.as_deref() {
                Some("true") => Some(Data::Bool(true)),
                Some("false") => Some(Data::Bool(false)),
                _ => config.bool(key).ok().map(Data::Bool),
            },
            Kind::Whole { .. } => match env {
                Some(v) => v.parse().ok().map(Data::Int),
                None => config.int(key).ok().map(Data::Int),
            },
            Kind::Color { .. } | Kind::Text { .. } => {
                env.or_else(|| config.string(key).ok()).map(Data::Text)
            }
        };
        match found {
            None => Ok(self.default()),
            // The limit is only for changes by others.
            Some(text) if matches!(self, Kind::Text { .. }) => Ok(text),
            Some(value) => self.accept(&value).ok_or("not allowed"),
        }
    }

    pub(crate) fn default(self) -> Data {
        match self {
            Kind::Switch { default } => default.into(),
            Kind::Whole { default, .. } => default.into(),
            Kind::Color { default } | Kind::Text { default, .. } => default.into(),
        }
    }

    /// `value` when the setting may be that.
    pub(crate) fn accept(self, value: &Data) -> Option<Data> {
        match (self, value) {
            (Kind::Switch { .. }, Data::Bool(v)) => Some((*v).into()),
            (Kind::Whole { min, max, .. }, Data::Int(v)) => {
                (min..=max).contains(v).then(|| (*v).into())
            }
            (Kind::Color { .. }, Data::Text(v)) => {
                let color = v.to_ascii_lowercase();
                is_color(&color).then(|| color.into())
            }
            (Kind::Text { max, .. }, Data::Text(v)) => {
                let fits = v.chars().count() <= max && !v.contains(char::is_control);
                fits.then(|| v.as_str().into())
            }
            _ => None,
        }
    }

    /// What it has to be, in words.
    pub(crate) fn limits(self) -> String {
        match self {
            Kind::Switch { .. } => "true or false".to_owned(),
            Kind::Whole { min, max, .. } => format!("a whole number from {min} to {max}"),
            Kind::Color { .. } => "a name of a colour or #rrggbb".to_owned(),
            Kind::Text { max, .. } => format!("a text of one line with at most {max} letters"),
        }
    }

    /// What it may be, in the words of a panel.
    pub(crate) fn shape(self) -> Data {
        match self {
            Kind::Switch { .. } => data!({ "kind": "yes-no" }),
            Kind::Whole { min, max, .. } => data!({ "kind": "whole", "from": min, "to": max }),
            Kind::Color { .. } => data!({ "kind": "color" }),
            Kind::Text { max, .. } => data!({
                "kind": "text", "most": i64::try_from(max).unwrap_or(i64::MAX),
            }),
        }
    }
}

/// A setting that was read.
#[derive(Debug)]
pub(crate) struct Known {
    pub(crate) key: &'static str,
    pub(crate) kind: Kind,
    /// What the plugin runs with.
    pub(crate) now: Data,
    /// Why nobody can change it in `config.toml`.
    pub(crate) fixed: Option<String>,
}

impl Known {
    /// What the plugin runs with after a restart.
    pub(crate) fn next(&self, options: &Options) -> Data {
        (self.kind.read(options.config, self.key)).unwrap_or_else(|_| self.kind.default())
    }
}

/// The settings read so far.
#[derive(Debug)]
pub(crate) struct Options {
    config: Config,
    /// The default `config.toml`.
    defaults: &'static str,
    known: Vec<Known>,
    /// Held while `config.toml` is read again and changed.
    changing: Mutex<()>,
}

impl Options {
    pub(crate) fn new(config: Config, defaults: &'static str) -> Options {
        Options {
            config,
            defaults,
            known: Vec::new(),
            changing: Mutex::new(()),
        }
    }

    /// Reads and notes a setting; one that is not allowed counts as the default, with a warning.
    fn read(&mut self, key: &'static str, kind: Kind) -> Data {
        let now = kind.read(self.config, key).unwrap_or_else(|_| {
            soulshale_plugin::warn!("{key} is not {}, using the default", kind.limits());
            kind.default()
        });
        self.known.push(Known {
            key,
            kind,
            now: now.clone(),
            fixed: env(key).map(|_| {
                let name = env_name(key);
                format!("The environment variable {name} sets it and wins over config.toml.")
            }),
        });
        now
    }

    pub(crate) fn switch(&mut self, key: &'static str, default: bool) -> bool {
        self.read(key, Kind::Switch { default })
            .to()
            .unwrap_or(default)
    }

    /// A whole number within `min..=max`.
    pub(crate) fn whole(&mut self, key: &'static str, (min, max): (i64, i64), default: i64) -> i64 {
        self.read(key, Kind::Whole { min, max, default })
            .to()
            .unwrap_or(default)
    }

    /// A colour, in small letters.
    pub(crate) fn color(&mut self, key: &'static str, default: &'static str) -> String {
        self.read(key, Kind::Color { default })
            .to()
            .unwrap_or_else(|_| default.to_owned())
    }

    /// A text; a panel may set one of at most `max` letters.
    pub(crate) fn text(&mut self, key: &'static str, max: usize, default: &'static str) -> String {
        self.read(key, Kind::Text { max, default })
            .to()
            .unwrap_or_else(|_| default.to_owned())
    }

    pub(crate) fn find(&self, key: &str) -> Option<&Known> {
        self.known.iter().find(|known| known.key == key)
    }

    /// Reads `config.toml` again, so that a change somebody has made by hand is seen. Nobody else
    /// changes it until the guard is gone.
    pub(crate) fn fresh(&self) -> Result<MutexGuard<'_, ()>> {
        let guard = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        raw::data::config_load(self.defaults)?;
        Ok(guard)
    }

    /// Writes these settings to `config.toml`, all or none. Whether they are on the disk for sure,
    /// also after a loss of power. `caller` is the plugin that asks.
    pub(crate) fn store(
        &self,
        _changing: &MutexGuard<'_, ()>,
        caller: &str,
        changes: &BTreeMap<&'static str, Data>,
    ) -> Result<bool> {
        if changes.is_empty() {
            return Ok(true);
        }
        let set = |key: &str, value: &Data| self.config.set(key, &toml(value));
        let known = self.known.iter().filter(|k| changes.contains_key(k.key));
        let old: Vec<_> = known.map(|known| (known.key, known.next(self))).collect();
        let saved = (changes.iter())
            .try_for_each(|(key, new)| set(key, new))
            .and_then(|()| self.config.save());
        if let Err(e) = saved {
            // A later change must not write these, too.
            for (key, old) in &old {
                let _ = set(key, old);
            }
            return Err(e);
        }
        let keys: Vec<&str> = changes.keys().copied().collect();
        soulshale_plugin::info!(
            "{caller} changed {} in config.toml, which counts after a restart",
            keys.join(", ")
        );
        Ok(synced())
    }

    /// The comment above `key` in the default `config.toml`, as one line.
    pub(crate) fn comment(&self, key: &str) -> String {
        comment(self.defaults, key)
    }
}

/// Waits until `config.toml` is on the disk.
fn synced() -> bool {
    let Ok(folder) = data_dir() else {
        return false;
    };
    // Windows syncs only what is open for writing.
    let file =
        (OpenOptions::new().read(true).write(cfg!(windows))).open(folder.join("config.toml"));
    let is_synced = file.and_then(|file| file.sync_all()).is_ok();
    // The new name of the file; not every file system can do it.
    if cfg!(unix) {
        let _ = File::open(folder).and_then(|folder| folder.sync_all());
    }
    is_synced
}

/// The comment above `key` (`chat.name` in the table `[chat]`) in a `config.toml`, as one line.
fn comment(defaults: &str, key: &str) -> String {
    let mut lines = Vec::new();
    let mut table = String::new();
    for line in defaults.lines() {
        if let Some(text) = line.strip_prefix('#') {
            lines.push(text.trim());
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            table = name.replace(']', ".");
        } else if let Some((k, _)) = line.split_once('=')
            && key.strip_prefix(&*table) == Some(k.trim())
        {
            break;
        }
        lines.clear();
    }
    lines.join(" ")
}

/// The environment variable of a key (`keep-days`: `SOULSHALE_TRIM__KEEP_DAYS`).
fn env_name(key: &str) -> String {
    format!(
        "SOULSHALE_TRIM__{}",
        key.to_ascii_uppercase()
            .replace('-', "_")
            .replace('.', "__")
    )
}

/// What the environment says about a key.
fn env(key: &str) -> Option<String> {
    (std::env::var(env_name(key)).ok()).map(|v| v.trim().to_owned())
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

/// A value of a setting in TOML.
fn toml(value: &Data) -> String {
    match value {
        Data::Bool(v) => v.to_string(),
        Data::Int(v) => v.to_string(),
        Data::Text(v) => quoted(v),
        _ => String::new(),
    }
}

/// `text` as a TOML string of one line.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
