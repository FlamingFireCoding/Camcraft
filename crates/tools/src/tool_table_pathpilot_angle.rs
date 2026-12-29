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
/// A number without a mark can be a length, and is named but not read. A
/// half angle must never pass as the point angle, for it spots too deep: with
/// a word for one anywhere in the name, only an "included" angle is read.
pub(crate) fn point_angle(lower: &str) -> PointAngle {
    let numbers = numbers(lower);
    let halves = speaks_of_a_half(&words(lower));
    let (mut stated, mut unclear): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    for (i, n) in numbers.iter().enumerate() {
        let of = if n.degrees { angle_of(lower, &numbers, i) } else { Of::Point };
        if of == Of::Other || !(n.degrees || (n.bare && is_point_angle(n.value))) {
            continue;
        }
        let read = n.degrees && of == Of::Point && is_point_angle(n.value) && (!halves || is_included(lower, &numbers, i));
        let list = if read { &mut stated } else { &mut unclear };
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

/// The words of `text`, without those that only join an angle to its name.
fn words(text: &str) -> Vec<&str> {
    let all = text.split(|c: char| !c.is_alphanumeric());
    all.filter(|w| !w.is_empty() && !matches!(*w, "angle" | "of" | "is" | "the")).collect()
}

/// "per side", "each side", "/side", "half angle", "p/s", "je Seite", "off axis".
fn speaks_of_a_half(words: &[&str]) -> bool {
    let part = |w: &str| ["side", "half", "halv", "seite", "halb"].iter().any(|p| w.contains(p));
    words.iter().any(|w| part(w) || matches!(*w, "per" | "each" | "ea" | "je" | "ps" | "axis")) || words.windows(2).any(|w| w == ["p", "s"])
}

/// The words between number `i` and the one ahead of it, and behind it.
fn gaps<'a>(lower: &'a str, numbers: &[Number], i: usize) -> (Vec<&'a str>, Vec<&'a str>) {
    let gap = |from: usize, to: usize| words(lower.get(from..to).unwrap_or_default());
    let before = i.checked_sub(1).and_then(|k| numbers.get(k)).map_or(0, |b| b.end);
    let after = numbers.get(i + 1).map_or(lower.len(), |a| a.start);
    numbers.get(i).map_or((Vec::new(), Vec::new()), |n| (gap(before, n.start), gap(n.end, after)))
}

/// Does the name call the angle `i` the included one, and nothing in it
/// speak against that? "140 deg included (70 per side)".
fn is_included(lower: &str, numbers: &[Number], i: usize) -> bool {
    let Some(n) = numbers.get(i) else { return false };
    let included = |w: Option<&&str>| w.is_some_and(|w| w.starts_with("incl"));
    let (ahead, behind) = gaps(lower, numbers, i);
    // "70 deg per side, included 140 deg": the half is the number ahead.
    let half_ahead = i.checked_sub(1).and_then(|k| numbers.get(k)).is_some_and(|b| b.value * 2.0 == n.value);
    (included(behind.first()) || (included(ahead.last()) && (half_ahead || !speaks_of_a_half(&ahead))))
        && !speaks_of_a_half(&behind)
        && numbers.iter().all(|o| !o.degrees || o.value <= n.value)
}

/// What a number with a degree mark is the angle of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Point,
    /// "30 deg helix", "rake 15 deg".
    Other,
    /// "70 deg primary relief": it can be either.
    Unclear,
}

fn angle_of(lower: &str, numbers: &[Number], i: usize) -> Of {
    let Some(n) = numbers.get(i) else { return Of::Unclear };
    let before = i.checked_sub(1).and_then(|k| numbers.get(k)).filter(|b| b.degrees);
    let after = numbers.get(i + 1).filter(|a| a.degrees);
    let ground = |w: &&str| matches!(*w, "rake" | "relief" | "clearance");
    let other = |w: Option<&&str>| w.is_some_and(|w| ground(w) || matches!(*w, "helix" | "spiral"));
    // One word between two angles, "90 deg helix 30 deg", belongs to the
    // angle that is no point angle, else to the one ahead of it.
    let ahead_wins = |a: &Number, b: &Number| !is_point_angle(a.value) || is_point_angle(b.value);
    let (ahead, behind) = gaps(lower, numbers, i);
    if other(behind.first()) && !(behind.len() == 1 && after.is_some_and(|a| !ahead_wins(n, a))) {
        return Of::Other;
    }
    if other(ahead.last()) && !(ahead.len() == 1 && before.is_some_and(|b| ahead_wins(b, n))) {
        // "70 deg primary relief 90 deg": the relief can be that of the 70.
        return if before.is_some_and(|b| is_point_angle(b.value)) { Of::Unclear } else { Of::Other };
    }
    let last_is_theirs = other(behind.last()) && after.is_some_and(|a| !is_point_angle(a.value));
    let own = behind.len() - usize::from(last_is_theirs);
    if behind[..own].iter().any(ground) { Of::Unclear } else { Of::Point }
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
