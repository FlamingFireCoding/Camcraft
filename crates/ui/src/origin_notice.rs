//! #8281: the standing notice of the last anchored origin a command
//! carried ("G54 moved with the stock from X.. to X.."). The status line
//! says it too, but the next write of the status (an agent's next call, a
//! click) replaces it within a frame; this notice keeps the words, on
//! their own, until the person closes its toast, a later move replaces
//! it, or the document is switched.
//! Provenance: our own code.

/// The words of the last origin move, and a serial bumped at each tell, so
/// the same words told again show again after a close.
#[derive(Default)]
pub struct OriginNotice {
    text: String,
    serial: u64,
}

impl OriginNotice {
    /// The notes of one command (each origin it carried or left behind),
    /// joined by "; "; nothing to tell keeps the standing notice.
    pub fn tell(&mut self, notes: &[String]) {
        if notes.is_empty() {
            return;
        }
        self.text = notes.join("; ");
        self.serial = self.serial.wrapping_add(1);
    }

    /// The words shown, empty when there is no notice.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// How many tells the notice has had.
    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// The document was switched: its origins are not the new one's.
    pub fn clear(&mut self) {
        self.text.clear();
        self.serial = self.serial.wrapping_add(1);
    }
}
