//! #9469: the point angle of a spot drill in a PathPilot tool description.
//! Provenance: our own reading of free text; the usual point angles (90 and
//! 120 degrees, 135 and 142 on carbide) are public handbook values.

/// The point angle of a spot drill whose row states none. Of the two usual
/// angles, 90 and 120, it gives the smaller depth: 90 would spot too deep
/// and mark the part when the real tool is 120. A blunter tool, 135 or 142
/// degrees, still spots wider than asked, but less than at the 118 degrees
/// of a twist drill.
pub(crate) const GUESSED_ANGLE: f64 = 120.0;

/// Can `degrees` be the point angle of a spot drill? 60 and less is a half
/// angle, a helix or a rake, and no drill point (`Tool::why_not_sane`).
fn is_point_angle(degrees: f64) -> bool {
    degrees > 60.0 && degrees <= 150.0
}

/// The point angle that a description states.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PointAngle {
    Stated(f64),
    /// Numbers that can be meant as the angle, and no one of them is it.
    Unclear(Vec<f64>),
    None,
}

impl PointAngle {
    pub(crate) fn degrees(&self) -> f64 {
        if let Self::Stated(a) = self { *a } else { GUESSED_ANGLE }
    }

    /// What the user must check, or `None` when the angle is stated.
    pub(crate) fn note(&self) -> Option<String> {
        let why = match self {
            Self::Stated(_) => return None,
            Self::None => "the table states no point angle".to_owned(),
            Self::Unclear(seen) => {
                let seen: Vec<String> = seen.iter().map(f64::to_string).collect();
                format!("its name does not state one clear point angle ({})", seen.join(", "))
            }
        };
        Some(format!("{why}: {GUESSED_ANGLE} degrees is a guess and sets the depth of a spot, check it on the tool"))
    }
}

struct Number {
    value: f64,
    /// It has a degree mark, or shares one: "90/120 deg".
    degrees: bool,
    /// It stands alone, with no unit.
    bare: bool,
    start: usize,
    /// The text behind the number and its degree mark.
    end: usize,
}

/// The point angle in the (lowercase) description. One number with a degree
/// mark that can be a point angle wins over every other angle in the text.
/// A number without a mark can be a length, and is named but not read.
pub(crate) fn point_angle(lower: &str) -> PointAngle {
    let numbers = numbers(lower);
    let (mut stated, mut unclear): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    for (i, n) in numbers.iter().enumerate() {
        let list = match owner_word(lower, &numbers, i) {
            Some("per" | "side" | "half") if n.degrees => &mut unclear,
            Some(_) => continue,
            None if n.degrees && is_point_angle(n.value) => &mut stated,
            None if n.degrees || (n.bare && is_point_angle(n.value)) => &mut unclear,
            None => continue,
        };
        if !list.contains(&n.value) {
            list.push(n.value);
        }
    }
    match stated.as_slice() {
        [one] => PointAngle::Stated(*one),
        [] if unclear.is_empty() => PointAngle::None,
        [] => PointAngle::Unclear(unclear),
        _ => PointAngle::Unclear(stated),
    }
}

/// The word that makes the degree number `i` another angle than that of the
/// point: "30 deg helix", "rake 15 deg", "45 deg per side".
fn owner_word<'a>(lower: &'a str, numbers: &[Number], i: usize) -> Option<&'a str> {
    let n = numbers.get(i).filter(|n| n.degrees)?;
    let before = i.checked_sub(1).and_then(|k| numbers.get(k));
    let after = numbers.get(i + 1);
    let gap = |from: usize, to: usize| -> Vec<&'a str> {
        let text = lower.get(from..to).unwrap_or_default();
        text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "angle").collect()
    };
    let other = |w: Option<&&'a str>| {
        w.copied().filter(|w| matches!(*w, "helix" | "spiral" | "rake" | "relief" | "per" | "side" | "half"))
    };
    // One word between two angles, "90 deg helix 30 deg", belongs to the
    // angle that is no point angle, else to the one ahead of it.
    let ahead_wins = |a: &Number, b: &Number| !is_point_angle(a.value) || is_point_angle(b.value);
    let behind = gap(n.end, after.map_or(lower.len(), |a| a.start));
    if let Some(w) = other(behind.first())
        && !(behind.len() == 1 && after.is_some_and(|a| a.degrees && !ahead_wins(n, a)))
    {
        return Some(w);
    }
    let ahead = gap(before.map_or(0, |b| b.end), n.start);
    other(ahead.last()).filter(|_| !(ahead.len() == 1 && before.is_some_and(|b| b.degrees && ahead_wins(b, n))))
}

fn numbers(lower: &str) -> Vec<Number> {
    let mut out: Vec<Number> = Vec::new();
    let mut at = 0;
    while let Some(start) = lower.get(at..).and_then(|t| t.find(|c: char| c.is_ascii_digit())).map(|p| at + p) {
        let (value, end) = number_at(lower, start);
        let tail = lower.get(end..).unwrap_or_default();
        let marked = after_degrees(tail);
        let alone = lower[..start].chars().next_back().is_none_or(|c| c.is_whitespace() || matches!(c, '(' | ','));
        let next = tail.split_whitespace().next().unwrap_or_default();
        let bare = alone
            && tail.chars().next().is_none_or(|c| c.is_whitespace() || matches!(c, ')' | ','))
            && !matches!(next, "mm" | "cm" | "in" | "inch" | "long" | "oal" | "loc" | "x" | "fl" | "flute" | "flutes" | "rpm");
        // "90/120 deg", "90-120 deg": the mark is that of both numbers.
        if marked.is_some()
            && let Some(last) = out.last_mut()
            && matches!(lower.get(last.end..start), Some("/" | "-" | ","))
            && is_point_angle(last.value)
        {
            last.degrees = true;
        }
        let behind = marked.map_or(end, |t| lower.len() - t.len());
        out.push(Number { value, degrees: marked.is_some(), bare, start, end: behind });
        at = behind.max(end);
    }
    out
}

/// The number at `start` and its end. "90,5 deg" has a decimal comma; in
/// "82,90 deg" and "12,90 deg" the comma parts two numbers.
fn number_at(lower: &str, start: usize) -> (f64, usize) {
    let end_of = |from: usize| {
        let text = lower.get(from..).unwrap_or_default();
        from + text.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len())
    };
    let value = |from: usize, to: usize| lower[from..to].trim_end_matches('.').replace(',', ".").parse::<f64>().unwrap_or(0.0);
    let end = end_of(start);
    if lower[end..].starts_with(',') {
        let long = end_of(end + 1);
        if long > end + 1 && is_point_angle(value(start, long)) && !is_point_angle(value(end + 1, long)) && after_degrees(&lower[long..]).is_some() {
            return (value(start, long), long);
        }
    }
    (value(start, end), end)
}

/// The text behind a degree mark at the start of `text`, or `None` when the
/// number before it is no angle. "Grad" is the German word.
fn after_degrees(text: &str) -> Option<&str> {
    let text = text.trim_start_matches([' ', '-']);
    if let Some(tail) = text.strip_prefix('°').or_else(|| text.strip_prefix('º')) {
        return Some(tail);
    }
    let end = text.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len());
    matches!(&text[..end], "deg" | "degs" | "degree" | "degrees" | "grad").then(|| &text[end..])
}
