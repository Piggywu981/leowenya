// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a command's output as it comes: the last lines for the log, and what it last said went
//! wrong. Cargo's build and the PowerShell launcher script both print free text, so this keeps the
//! last lines and recognises Rust's `error:` and the script's `ERROR:` as failures.

use std::collections::VecDeque;

/// How many of the last lines are kept for the log.
pub const KEPT: usize = 400;

/// What's known of a running command from its output.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tracker {
    /// The last lines, for the log.
    pub lines: VecDeque<String>,
    /// What went wrong, if said: `error: …` (Cargo) or `ERROR: …` (the script).
    pub error: Option<String>,
}

impl Tracker {
    /// No special stages: both commands are free text.
    pub fn build(_stages: Option<&str>) -> Self {
        Self::default()
    }

    pub fn plain() -> Self {
        Self::default()
    }

    /// Takes one line of output.
    pub fn feed(&mut self, line: &str) {
        let text = line.trim_end_matches(['\r', '\n']).to_owned();
        // Cargo writes both `error: …` and `error[E0432]: …`; the script writes `ERROR: …`.
        // Drop the leading `error` but keep the code: it is the useful part of the line.
        let error = text
            .strip_prefix("error: ")
            .or_else(|| text.strip_prefix("ERROR: "))
            .or_else(|| {
                if text.starts_with("error[") {
                    Some(&text["error".len()..])
                } else {
                    None
                }
            });
        if let Some(error) = error {
            self.error = Some(error.trim().to_owned());
        }
        if self.lines.len() == KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(text);
    }

    /// No determinate progress: neither command reports a fraction.
    pub fn progress(&self) -> Option<f32> {
        None
    }

    /// No named stage.
    pub fn stage(&self) -> Option<String> {
        None
    }

    /// The last line worth showing with a failure.
    pub fn last_words(&self) -> Option<String> {
        self.error.clone().or_else(|| {
            self.lines
                .iter()
                .rev()
                .find(|line| !line.trim().is_empty())
                .map(|line| line.trim().to_owned())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_lines() {
        let mut tracker = Tracker::plain();
        for n in 0..KEPT + 10 {
            tracker.feed(&format!("line {n}\r"));
        }
        assert_eq!(tracker.lines.len(), KEPT);
        assert_eq!(tracker.lines.front().unwrap(), "line 10");
        assert_eq!(tracker.progress(), None);
        assert_eq!(tracker.stage(), None);
    }

    #[test]
    fn cargo_and_script_errors_are_kept() {
        let mut tracker = Tracker::plain();
        tracker.feed("   Compiling victory v0.1.0");
        tracker.feed("error[E0432]: unresolved import `foo`");
        assert_eq!(
            tracker.last_words().as_deref(),
            Some("[E0432]: unresolved import `foo`")
        );
        let mut script = Tracker::plain();
        script.feed("ERROR: VICTORY_TEXTURE_ROOM_PERCENT out of range");
        assert_eq!(
            script.last_words().as_deref(),
            Some("VICTORY_TEXTURE_ROOM_PERCENT out of range")
        );
    }
}
