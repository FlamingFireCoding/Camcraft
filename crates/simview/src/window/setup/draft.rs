//! The draft of the setup that the pop-ups edit: each value as the text that
//! the user typed. It becomes arguments of a check through the readers of the
//! command line, so a value is good here when it is good there.
//! Provenance: our own model over our own command line.

use std::collections::BTreeMap;

use super::command;
use crate::check::args::{self, Args, Parsed, StockForm};
use crate::check::tmap::{self, HoleTool, ToolSpec};

/// The end of a cutter, as the pop-up offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum End {
    #[default]
    NotStated,
    Flat,
    Ball,
    Bull,
    Drill,
}

impl End {
    pub(super) const ALL: [Self; 5] = [Self::NotStated, Self::Flat, Self::Ball, Self::Bull, Self::Drill];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::NotStated => "not stated",
            Self::Flat => "flat",
            Self::Ball => "ball",
            Self::Bull => "bull",
            Self::Drill => "drill",
        }
    }

    /// Whether the end itself has an edge at the centre of the tool.
    pub(super) fn cuts_at_centre(self) -> bool {
        matches!(self, Self::Ball | Self::Drill)
    }
}

/// One tool, each size as it was typed; an empty text states nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Tool {
    pub number: String,
    /// The user added the row, or the program names the number: the number of
    /// a tool that was stated before does not change.
    pub added: bool,
    /// The program names this number and no tool has it. A row that stays
    /// empty states no tool.
    pub offered: bool,
    pub diameter: String,
    pub end: End,
    /// The corner radius of a bull, or the point angle of a drill.
    pub end_value: String,
    pub flute: String,
    pub shank: [String; 2],
    pub holder: [String; 2],
    pub hole: Option<HoleTool>,
    pub center: Option<bool>,
    pub probe: bool,
}

fn text(value: Option<f64>) -> String {
    value.map_or_else(String::new, |v| v.to_string())
}

impl Tool {
    fn of(number: u32, t: &ToolSpec) -> Self {
        let (end, end_value) = match (t.ball, t.flat, t.corner, t.point) {
            (true, ..) => (End::Ball, String::new()),
            (_, true, ..) => (End::Flat, String::new()),
            (_, _, Some(r), _) => (End::Bull, r.to_string()),
            (_, _, _, Some(a)) => (End::Drill, a.to_string()),
            _ => (End::NotStated, String::new()),
        };
        // What the reader puts in by itself is not a word of the user.
        let implied = (t.hole.is_some() && t.center_cut == Some(false)) || (end.cuts_at_centre() && t.center_cut == Some(true));
        Self {
            number: number.to_string(),
            added: false,
            offered: false,
            diameter: t.diameter.to_string(),
            end,
            end_value,
            flute: text(t.flute),
            shank: [text(t.shank.map(|b| b.0)), text(t.shank.map(|b| b.1))],
            holder: [text(t.holder.map(|b| b.0)), text(t.holder.map(|b| b.1))],
            hole: t.hole,
            center: if implied { None } else { t.center_cut },
            probe: t.probe,
        }
    }

    fn untouched(&self) -> bool {
        *self == Self { number: self.number.clone(), added: self.added, offered: self.offered, ..Self::default() }
    }

    /// Add this tool to `map`, or say why it is not a tool.
    fn read(&self, map: &mut BTreeMap<u32, ToolSpec>) -> Result<(), String> {
        let typed = self.number.trim();
        let n: u32 = typed.parse().map_err(|_| format!("--tools: {typed:?} is not a tool number such as 1"))?;
        // A separator in a field would be read as the next word of the T map.
        let number = |word: &str, value: &str| match args::number(word, value) {
            Some(_) => Ok(value.trim().to_owned()),
            None => Err(format!("--tools: T{n}: {word} must be a positive length, not {value:?}")),
        };
        let filled = |value: &str| !value.trim().is_empty();
        let mut words = vec![if filled(&self.diameter) { number("diameter", &self.diameter)? } else { String::new() }];
        match self.end {
            End::NotStated => {}
            End::Flat | End::Ball => words.push(self.end.name().to_owned()),
            End::Bull | End::Drill => {
                let word = if self.end == End::Bull { "corner" } else { "point" };
                let value = if filled(&self.end_value) { number(word, &self.end_value)? } else { String::new() };
                words.push(format!("{word}={value}"));
            }
        }
        if self.probe {
            words.push("probe".to_owned());
        }
        if filled(&self.flute) {
            words.push(format!("flute={}", number("flute", &self.flute)?));
        }
        for (word, [d, l]) in [("shank", &self.shank), ("holder", &self.holder)] {
            if filled(d) || filled(l) {
                if !filled(d) || !filled(l) {
                    return Err(format!("--tools: T{n}: {word} needs a diameter and a length"));
                }
                words.push(format!("{word}={}x{}", number(word, d)?, number(word, l)?));
            }
        }
        if let Some(centre) = self.center {
            words.push(if centre { "center-cut" } else { "no-center-cut" }.to_owned());
        }
        if let Some(kind) = self.hole {
            words.push(kind.word().to_owned());
        }
        tmap::tool_map(&format!("T{n}={}", words.join(":")), map).map_err(|why| {
            if why.contains(&format!("T{n}")) { why } else { why.replacen("--tools:", &format!("--tools: T{n}:"), 1) }
        })
    }
}

/// A value that the user states or not: a point in X, Y and Z.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Point {
    pub stated: bool,
    pub at: [String; 3],
}

impl Point {
    fn of(value: Option<&[f64; 3]>) -> Self {
        value.map_or_else(Self::default, |v| Self { stated: true, at: v.map(|v| v.to_string()) })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Draft {
    /// The sim job gives the stock, the tools and the workholding.
    pub job: bool,
    pub tools: Vec<Tool>,
    /// The row of `tools` that the form shows.
    pub selected: usize,
    pub stock: [String; 6],
    /// The form of the stock. A mesh comes from the command line and is kept as it is.
    pub form: StockForm,
    pub fixtures: Vec<[String; 6]>,
    pub no_fixture: bool,
    /// G54 to G59.
    pub wcs: [Point; 6],
    pub start: Point,
}

/// The T numbers that the words of a program name. A comment names none.
pub(super) fn tool_words(program: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for line in program.lines() {
        let mut depth = 0u32;
        let mut code = String::new();
        for c in line.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                ';' if depth == 0 => break,
                c if depth == 0 && !c.is_whitespace() => code.push(c.to_ascii_uppercase()),
                _ => {}
            }
        }
        for rest in code.split('T').skip(1) {
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(n) = digits.parse::<u32>()
                && n > 0
            {
                out.push(n);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

impl Draft {
    /// The setup of `a`, with a row for each T number of `program` that has no tool.
    pub(super) fn of(a: &Args, program: &[u32]) -> Self {
        let job = a.job.is_some();
        let mut draft = Self {
            job,
            tools: a.tools.iter().map(|(n, t)| Tool::of(*n, t)).collect(),
            selected: 0,
            stock: if job || matches!(a.form, StockForm::Mesh(_)) { Default::default() } else { a.stock.map(|v| v.to_string()) },
            form: a.form.clone(),
            fixtures: a.fixtures.iter().map(|b| b.map(|v| v.to_string())).collect(),
            no_fixture: a.no_fixture,
            wcs: std::array::from_fn(|i| Point::of(u8::try_from(i + 1).ok().and_then(|n| a.wcs.get(&n)))),
            start: Point::of(a.start.as_ref()),
        };
        draft.offer(program);
        draft
    }

    /// Add an empty row for each T number of `program` that no row has.
    pub(super) fn offer(&mut self, program: &[u32]) {
        if self.job {
            return;
        }
        for n in program {
            if !self.tools.iter().any(|t| t.number.trim().parse() == Ok(*n)) {
                self.tools.push(Tool { number: n.to_string(), offered: true, ..Tool::default() });
            }
        }
        self.tools.sort_by_key(|t| t.number.trim().parse::<u32>().unwrap_or(u32::MAX));
    }

    /// Show the tool T`n`, where a row has it.
    pub(super) fn select(&mut self, n: u32) {
        if let Some(i) = self.tools.iter().position(|t| t.number == n.to_string()) {
            self.selected = i;
        }
    }

    /// Whether the two state the same: which row the form shows is no difference.
    pub(super) fn same(&self, other: &Self) -> bool {
        Self { selected: 0, ..self.clone() } == Self { selected: 0, ..other.clone() }
    }

    /// The arguments of a check of `base` with this setup, or why a value is not good.
    pub(super) fn args(&self, base: &Args) -> Result<Args, String> {
        let mut out = base.clone();
        out.wcs.clear();
        out.start = None;
        let joined = |values: &[String]| values.iter().map(|v| v.trim()).collect::<Vec<_>>().join(",");
        if !self.job {
            out.tools.clear();
            for tool in self.tools.iter().filter(|t| !(t.offered && t.untouched())) {
                tool.read(&mut out.tools)?;
            }
            if out.tools.is_empty() {
                return Err("--tools states no tool".to_owned());
            }
            out.form = self.form.clone();
            out.stock = match self.form {
                StockForm::Mesh(_) => [0.0; 6],
                _ => args::boxed("--stock", &joined(&self.stock)).map_err(|why| format!("Stock: {why}"))?,
            };
            out.fixtures.clear();
            for (i, values) in self.fixtures.iter().enumerate() {
                let b = args::boxed("--fixture", &joined(values)).map_err(|why| format!("Box {}: {why}", i + 1))?;
                out.fixtures.push(b);
            }
            out.no_fixture = self.no_fixture;
        }
        for (i, point) in self.wcs.iter().enumerate().filter(|(_, p)| p.stated) {
            let word = format!("G{}", 54 + i);
            let (n, at) = args::wcs(&format!("{word}={}", joined(&point.at))).map_err(|why| format!("{word}: {why}"))?;
            out.wcs.insert(n, at);
        }
        if self.start.stated {
            let v = args::numbers("--start", &joined(&self.start.at), ',', 3).map_err(|why| format!("Start: {why}"))?;
            out.start = Some([v[0], v[1], v[2]]);
        }
        // The rules between two options are those of the command line.
        match args::parse(&command::words(&out))? {
            Parsed::Run(read) => Ok(*read),
            Parsed::Help => Err("a value reads as a call for help".to_owned()),
        }
    }
}
