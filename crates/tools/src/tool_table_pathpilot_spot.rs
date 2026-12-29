//! #9469: the words and the point angle of a spot drill in a PathPilot tool
//! description. Provenance: our own reading of free text; the usual point
//! angles (90 and 120 degrees, 142 on carbide) are public handbook values.

/// The point angle of a spot drill whose row states none. Of the two usual
/// angles, 90 and 120, a guess that is too blunt makes the spot too
/// small; 90 would make it too deep and mark the part when the real tool is 120.
pub(crate) const GUESSED_ANGLE: f64 = 120.0;

/// The point angles that a description can state. A number outside is a
/// helix, a half angle or an error, and never sets the depth of a spot.
const STATED: std::ops::RangeInclusive<f64> = 60.0..=150.0;

/// Does the (lowercase) description call the tool a spot drill? The words
/// must stand together: "drill for spot welds" and "spotface drill" do not.
pub(crate) fn is_spot_drill(lower: &str) -> bool {
    let words: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    (0..words.len()).any(|i| {
        let word = |k: usize| words.get(k).copied().unwrap_or_default();
        let ahead = i.checked_sub(1).map_or("", word);
        let named = match word(i) {
            "spotdrill" | "spotdrills" => true,
            "spot" | "spotting" => {
                matches!(word(i + 1), "drill" | "drills" | "drl")
                    || (ahead == "nc" && !matches!(word(i + 1), "weld" | "welds" | "welding" | "face" | "facer" | "facing"))
            }
            _ => false,
        };
        // "drill after spot drill" speaks of a different tool.
        named && !matches!(ahead, "after" | "before" | "for" | "no" | "not" | "without" | "o" | "needs")
    })
}

/// The point angle that the (lowercase) description states in degrees, or
/// `None` when it states none, or more than one.
pub(crate) fn stated_angle(lower: &str) -> Option<f64> {
    let mut found: Option<f64> = None;
    let mut at = 0;
    while let Some(start) = lower.get(at..)?.find(|c: char| c.is_ascii_digit()).map(|p| at + p) {
        let rest = &lower[start..];
        let len = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        at = start + len;
        let Some(tail) = after_degrees(&rest[len..]) else { continue };
        // A helix has its own angle.
        let next = tail.split(|c: char| !c.is_ascii_alphanumeric()).find(|w| !w.is_empty()).unwrap_or_default();
        if next == "helix" {
            continue;
        }
        // "90/120 deg", "90-120 deg", "90,5 deg" and "45 deg per side" are
        // not one point angle that this reader can take.
        let mut ahead = lower[..start].chars().rev();
        let joined = matches!(ahead.next(), Some('/' | '-' | ',')) && ahead.next().is_some_and(|c| c.is_ascii_digit());
        let angle = rest[..len].trim_end_matches('.').parse::<f64>().ok().filter(|a| STATED.contains(a))?;
        if joined || matches!(next, "per" | "side" | "half") || found.is_some_and(|f| f != angle) {
            return None;
        }
        found = Some(angle);
    }
    found
}

/// The text behind a degree mark at the start of `text`, or `None` when the
/// number before it is no angle.
fn after_degrees(text: &str) -> Option<&str> {
    let text = text.trim_start_matches([' ', '-']);
    if let Some(tail) = text.strip_prefix('°').or_else(|| text.strip_prefix('º')) {
        return Some(tail);
    }
    let end = text.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len());
    matches!(&text[..end], "deg" | "degs" | "degree" | "degrees").then(|| &text[end..])
}
