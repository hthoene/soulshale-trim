//! The plugin's chat lines as JSON text components, in the colours of the server's own
//! answers: translation keys `soulshale.command.trim.<key>` with an English fallback.

use serde_json::{Value, json};

/// The name, and what can be clicked or typed.
pub(crate) const ACCENT: &str = "#e6b04a";
/// `»` and `·`.
pub(crate) const MARKS: &str = "dark_gray";
/// Plain text.
pub(crate) const TEXT: &str = "gray";
/// Values and titles.
pub(crate) const VALUE: &str = "white";
/// Refusals, mistakes and values that are a problem.
pub(crate) const ERROR: &str = "red";

/// The name in front of the plugin's messages and their colours (`[chat]` of `config.toml`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Look {
    pub(crate) name: String,
    pub(crate) accent: String,
    pub(crate) marks: String,
    pub(crate) text: String,
    pub(crate) values: String,
    pub(crate) errors: String,
}

#[cfg(test)]
impl Default for Look {
    fn default() -> Look {
        Look {
            name: "Trim".to_owned(),
            accent: ACCENT.to_owned(),
            marks: MARKS.to_owned(),
            text: TEXT.to_owned(),
            values: VALUE.to_owned(),
            errors: ERROR.to_owned(),
        }
    }
}

impl Look {
    /// The lines of an answer as they are sent: the name in front of the first one, the others
    /// indented.
    pub(crate) fn answer(&self, lines: &[Line]) -> Vec<Line> {
        let named = lines.iter().enumerate().map(|(i, line)| {
            let front = if i > 0 {
                Line::text("  ")
            } else if self.name.is_empty() {
                Line::text("")
            } else {
                Line::text("")
                    .append(Line::colored(self.name.as_str(), ACCENT))
                    .append(Line::colored(" » ", MARKS))
            };
            let mut line = front.append(line.clone());
            self.recolor(&mut line.0);
            line
        });
        named.collect()
    }

    /// Changes the default colours in `v` to the configured ones.
    fn recolor(&self, v: &mut Value) {
        match v {
            Value::Array(parts) => parts.iter_mut().for_each(|part| self.recolor(part)),
            Value::Object(fields) => {
                for (key, value) in fields {
                    if key != "color" {
                        self.recolor(value);
                        continue;
                    }
                    let color = match value.as_str() {
                        Some(ACCENT) => &self.accent,
                        Some(MARKS) => &self.marks,
                        Some(TEXT) => &self.text,
                        Some(VALUE) => &self.values,
                        Some(ERROR) => &self.errors,
                        _ => continue,
                    };
                    *value = Value::String(color.clone());
                }
            }
            _ => {}
        }
    }
}

/// A text component.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line(Value);

impl Line {
    /// Plain text.
    pub(crate) fn text(text: impl Into<String>) -> Line {
        Line(json!({ "text": text.into() }))
    }

    /// Text in a colour.
    fn colored(text: impl Into<String>, color: &str) -> Line {
        Line(json!({ "text": text.into(), "color": color }))
    }

    /// Appends `other`.
    #[must_use]
    pub(crate) fn append(mut self, other: Line) -> Line {
        let extra = self.0.as_object_mut().and_then(|o| {
            o.entry("extra")
                .or_insert_with(|| Value::Array(Vec::new()))
                .as_array_mut()
        });
        if let Some(extra) = extra {
            extra.push(other.0);
        }
        self
    }

    fn with(mut self, key: &str, value: Value) -> Line {
        if let Some(o) = self.0.as_object_mut() {
            o.entry(key).or_insert(value);
        }
        self
    }

    /// Shows `details` on hover.
    #[must_use]
    pub(crate) fn hover(self, details: Line) -> Line {
        let Line(text) = text(details);
        self.with(
            "hover_event",
            json!({ "action": "show_text", "value": text }),
        )
    }

    /// The JSON of the component.
    pub(crate) fn json(&self) -> String {
        self.0.to_string()
    }

    /// The text for the console: translations by their fallback, hover and clicks left out.
    pub(crate) fn plain(&self) -> String {
        let mut out = String::new();
        plain(&self.0, &mut out);
        out
    }
}

fn plain(v: &Value, out: &mut String) {
    if let Some(text) = v.get("text").and_then(Value::as_str) {
        out.push_str(text);
    }
    if let Some(fallback) = v.get("fallback").and_then(Value::as_str) {
        let args: Vec<String> = v
            .get("with")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|arg| {
                        let mut s = String::new();
                        plain(arg, &mut s);
                        s
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut args = args.into_iter();
        let mut rest = fallback;
        while let Some(i) = rest.find("%s") {
            out.push_str(&rest[..i]);
            out.push_str(&args.next().unwrap_or_default());
            rest = &rest[i + 2..];
        }
        out.push_str(rest);
    }
    for extra in v
        .get("extra")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        plain(extra, out);
    }
}

/// A text of the trim commands: key `soulshale.command.trim.<key>`, English fallback, its
/// `%s` filled with `args`.
pub(crate) fn t(key: &str, fallback: &str, args: Vec<Line>) -> Line {
    let with: Vec<Value> = args.into_iter().map(|a| a.0).collect();
    let mut v = json!({
        "translate": format!("soulshale.command.trim.{key}"),
        "fallback": fallback,
    });
    if !with.is_empty() {
        v["with"] = Value::Array(with);
    }
    Line(v)
}

fn paint(line: Line, color: &str) -> Line {
    line.with("color", Value::String(color.to_owned()))
}

/// A number, a name or a place.
pub(crate) fn value(text: impl Into<String>) -> Line {
    Line::colored(text, VALUE)
}

/// Plain text.
pub(crate) fn text(line: Line) -> Line {
    paint(line, TEXT)
}

/// What went wrong.
pub(crate) fn error(line: Line) -> Line {
    paint(line, ERROR)
}

/// The part of an error that is wrong.
pub(crate) fn faulty(text: impl Into<String>) -> Line {
    Line::colored(text, ERROR).with("underlined", json!(true))
}

/// What went wrong, then the way out.
pub(crate) fn hinted(refusal: Line, hint: Line) -> Line {
    Line::text("")
        .append(error(refusal))
        .append(Line::text(" "))
        .append(text(hint))
}

/// The title of an answer of several lines or of a part of it.
pub(crate) fn title(line: Line) -> Line {
    paint(line, VALUE)
}

/// `Label: value`.
pub(crate) fn field(label: Line, value: Line) -> Line {
    Line::colored("", TEXT)
        .append(label)
        .append(Line::text(": "))
        .append(value)
}

/// `parts` with ` · ` between them.
pub(crate) fn joined(parts: impl IntoIterator<Item = Line>) -> Line {
    let mut line = Line::text("");
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            line = line.append(Line::colored(" · ", MARKS));
        }
        line = line.append(part);
    }
    line
}

/// `label` puts `command` into the chat field on a click, with `what` it does on hover.
pub(crate) fn fill(label: Line, command: &str, what: Line) -> Line {
    paint(label, ACCENT)
        .with(
            "click_event",
            json!({ "action": "suggest_command", "command": command }),
        )
        .hover(what)
}

/// `label` puts `command` into the chat field.
pub(crate) fn action(label: &str, command: &str) -> Line {
    fill(
        Line::text(label),
        command,
        Line::text(format!("Fills in {command}")),
    )
}

/// A command to type as it stands; a click puts it into the chat field.
pub(crate) fn command(command: &str) -> Line {
    fill(
        Line::text(command),
        command,
        Line::text("Click to put it into the chat field"),
    )
}

/// A whole number with thousands separators: `1,234,567`.
pub(crate) fn number(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() * 2);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Bytes as `12.3 MiB`.
pub(crate) fn bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    #[allow(clippy::cast_precision_loss, reason = "an approximate size")]
    let mut v = n as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit + 1 < UNITS.len() {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}

/// An area of `chunks` in km² or m².
pub(crate) fn area(chunks: u64) -> String {
    let m2 = chunks.saturating_mul(256);
    if m2 >= 1_000_000 {
        #[allow(clippy::cast_precision_loss, reason = "an approximate area")]
        let km2 = m2 as f64 / 1e6;
        format!("{km2:.2} km²")
    } else {
        format!("{} m²", number(m2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_carry_the_name_once_and_the_configured_colours() {
        let lines = [
            title(Line::text("Status")),
            joined([text(Line::text("paused")), action("cancel", "/trim cancel")]),
        ];
        let sent = Look::default().answer(&lines);
        let plain: Vec<String> = sent.iter().map(Line::plain).collect();
        assert_eq!(plain, ["Trim » Status", "  paused · cancel"]);
        assert!(sent[0].json().contains(ACCENT));
        assert!(sent[1].json().contains("suggest_command"));

        let look = Look {
            name: String::new(),
            accent: "#123456".to_owned(),
            ..Look::default()
        };
        let sent = look.answer(&lines);
        assert_eq!(sent[0].plain(), "Status");
        assert!(sent[1].json().contains("#123456"));
        assert!(!sent[1].json().contains(ACCENT));
    }
}
