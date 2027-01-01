//! The command line of the check that the window shows: the words of
//! `camcraft-sim check` for its arguments, quoted for a shell. `args::parse`
//! reads the words back to the same arguments.
//! Provenance: our own writer of our own command line; the quoting rules are
//! those of a POSIX shell, and of PowerShell and the Microsoft C runtime.

use crate::check::args::{Args, StockForm, ToolSpec, ROUND_WORDS};
use crate::check::length::LengthComp;
use camcraft_gcode::DReading;

/// The shell that the command is quoted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    Posix,
    Windows,
}

impl Shell {
    /// The shell of the machine that the window runs on.
    #[must_use]
    pub fn here() -> Self {
        if cfg!(windows) { Self::Windows } else { Self::Posix }
    }
}

/// The T map word of one tool.
fn tool(n: u32, t: &ToolSpec) -> String {
    let mut s = format!("T{n}={}", t.diameter);
    if t.flat {
        s.push_str(":flat");
    }
    if t.ball {
        s.push_str(":ball");
    }
    if let Some(r) = t.corner {
        s.push_str(&format!(":corner={r}"));
    }
    if let Some(a) = t.point {
        s.push_str(&format!(":point={a}"));
    }
    if t.probe {
        s.push_str(":probe");
    }
    if let Some(f) = t.flute {
        s.push_str(&format!(":flute={f}"));
    }
    if let Some((d, l)) = t.shank {
        s.push_str(&format!(":shank={d}x{l}"));
    }
    if let Some((d, l)) = t.holder {
        s.push_str(&format!(":holder={d}x{l}"));
    }
    if let Some(centre) = t.center_cut {
        s.push_str(if centre { ":center-cut" } else { ":no-center-cut" });
    }
    if let Some(kind) = t.hole {
        s.push(':');
        s.push_str(kind.word());
    }
    s
}

fn list(values: &[f64]) -> String {
    values.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

/// The words after `check` for the arguments `a`.
#[must_use]
pub fn words(a: &Args) -> Vec<String> {
    // A program whose name starts as an option does is named from its folder.
    let program = if a.program.starts_with('-') { format!("./{}", a.program) } else { a.program.clone() };
    let mut out = vec![program];
    let mut add = |name: &str, value: String| out.extend([name.to_owned(), value]);
    let files = [("--job", &a.job), ("--setup", &a.setup), ("--machine", &a.machine), ("--post", &a.post), ("--dialect", &a.dialect)];
    for (name, value) in files {
        if let Some(value) = value {
            add(name, value.clone());
        }
    }
    if a.no_post {
        add("--post", "none".to_owned());
    }
    if a.job.is_none() {
        add("--stock", match &a.form {
            StockForm::Box => list(&a.stock),
            StockForm::Round(axis) => format!("{},{}", list(&a.stock), ROUND_WORDS[*axis % 3]),
            StockForm::Mesh(file) => file.clone(),
        });
        add("--tools", a.tools.iter().map(|(n, t)| tool(*n, t)).collect::<Vec<_>>().join(","));
    }
    for (n, at) in &a.wcs {
        add("--wcs", format!("G{}={}", 53 + u32::from(*n), list(at)));
    }
    for b in &a.fixtures {
        add("--fixture", list(b));
    }
    if let Some(cell) = a.cell {
        add("--cell", cell.to_string());
    }
    if let Some(start) = a.start {
        add("--start", list(&start));
    }
    if !a.passive_m.is_empty() {
        add("--passive-m", a.passive_m.iter().map(ToString::to_string).collect::<Vec<_>>().join(","));
    }
    if let Some(sense) = a.indexed_a {
        let name = if a.continuous_a { "--continuous-a" } else { "--indexed-a" };
        add(name, if sense.reversed { "-X" } else { "+X" }.to_owned());
    }
    if let Some(comp) = a.comp {
        add("--comp", match comp { DReading::Radius => "radius", DReading::Wear => "wear" }.to_owned());
    }
    if let Some(length) = a.length_comp {
        add("--length-comp", match length { LengthComp::Program => "program", LengthComp::Machine => "machine" }.to_owned());
    }
    if a.no_fixture {
        out.push("--no-fixture".to_owned());
    }
    out
}

/// `word` as `shell` reads it as one argument.
fn quoted(word: &str, shell: Shell) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._/+-".contains(c) || (shell == Shell::Windows && "\\:".contains(c));
    if !word.is_empty() && word.chars().all(plain) {
        return word.to_owned();
    }
    match shell {
        Shell::Posix => format!("'{}'", word.replace('\'', "'\\''")),
        // PowerShell reads `$` and a backtick in double quotes, and cmd reads `%`.
        Shell::Windows if word.contains(['$', '`', '%', '"']) => format!("'{}'", word.replace('\'', "''")),
        Shell::Windows => {
            // A backslash before the closing quote would take the quote as a letter.
            let trailing = word.len() - word.trim_end_matches('\\').len();
            format!("\"{word}{}\"", "\\".repeat(trailing))
        }
    }
}

/// The whole command for `a`.
#[must_use]
pub fn command(a: &Args, shell: Shell) -> String {
    let mut out = "camcraft-sim check".to_owned();
    for word in words(a) {
        out.push(' ');
        out.push_str(&quoted(&word, shell));
    }
    out
}
