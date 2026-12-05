// SPDX-License-Identifier: GPL-3.0-or-later

//! One block of text for a bug report: what the launcher is, how it is set up, and what the last
//! command said — with everything that belongs to the player taken out. A report is meant to be
//! pasted where anyone can read it, so this keeps a short list of what may stay rather than a list
//! of what must go: the home folder becomes `%USERPROFILE%`, a run of hex digits becomes `<hash>`
//! (shader and pipeline hashes are the game's own bytes, and the asset policy keeps those out of
//! the repository too), and every address becomes `<address>` except the status codes that say
//! what went wrong, which are the whole point of the report.
//!
//! The shape is borrowed from `mandy`'s `tools/bug_report_info.py`, which redacts the same way for
//! the same reason. Plain logic over slices, so the tests can say what survives.

/// How many lines the whole report has at most.
pub const MAX_LINES: usize = 24;

/// How long one line may be, in characters.
pub const MAX_LINE: usize = 200;

/// The keys whose value is hidden: what a run names the game's own shaders and pipelines by.
const SECRET_KEYS: [&str; 5] = ["hash=", "pso=", "program=", "shader=", "container="];

/// What the report is made of, before redaction.
#[derive(Debug, Clone)]
pub struct Setup<'a> {
    /// The launcher's version.
    pub version: &'a str,
    /// The language the window is in, as it shows it.
    pub language: &'a str,
    /// The settings that change what runs, in order: name and value.
    pub summary: Vec<(&'a str, String)>,
    /// The switches Play passes, as `NAME=value` pairs; empty when none are changed.
    pub switches: &'a str,
    /// The three folders, in order: name and path.
    pub paths: Vec<(&'a str, &'a str)>,
    /// The status line, as the window shows it.
    pub status: &'a str,
    /// The command that ran or is running, as the log shows it.
    pub command: Option<&'a str>,
    /// The last lines of its output.
    pub lines: &'a [String],
    /// The player's home folder, to take out of every path.
    pub home: Option<&'a str>,
}

/// The report, redacted and bounded.
pub fn for_a_bug_report(setup: &Setup<'_>) -> String {
    let mut head: Vec<String> = vec![
        format!("Leonwenya {} — report", setup.version),
        format!("Language: {}", setup.language),
    ];
    for (name, value) in &setup.summary {
        head.push(format!("{name}: {}", value.trim()));
    }
    head.push(format!(
        "Switches: {}",
        if setup.switches.trim().is_empty() {
            "none changed"
        } else {
            setup.switches.trim()
        }
    ));
    for (name, path) in &setup.paths {
        head.push(format!(
            "{name}: {}",
            match path.trim() {
                "" => "(the script's folder)",
                path => path,
            }
        ));
    }
    head.push(format!("Status: {}", setup.status.trim()));
    if let Some(command) = setup.command {
        head.push(format!("Command: {command}"));
    }
    // The output gets what the head leaves of the budget, and at least one line, because a report
    // with no output at all says nothing about what went wrong.
    let room = MAX_LINES.saturating_sub(head.len() + 1).max(1);
    let seen: Vec<&String> = setup
        .lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let tail = &seen[seen.len().saturating_sub(room)..];
    let mut out = String::new();
    for line in &head {
        push(&mut out, &redact(line, setup.home));
    }
    if !tail.is_empty() {
        push(
            &mut out,
            &format!("Output (last {} lines):", tail.len()),
        );
        for line in tail {
            push(&mut out, &redact(line, setup.home));
        }
    }
    out
}

/// One line, cut to [`MAX_LINE`].
fn push(out: &mut String, line: &str) {
    let mut kept: String = line.chars().take(MAX_LINE.saturating_sub(1)).collect();
    if line.chars().count() > MAX_LINE {
        kept.push('…');
    }
    out.push_str(kept.trim_end());
    out.push('\n');
}

/// The text with the player's own parts taken out.
pub fn redact(text: &str, home: Option<&str>) -> String {
    let text = match home.map(str::trim) {
        Some(home) if !home.is_empty() => replace_ignoring_case(text, home, "%USERPROFILE%"),
        _ => text.to_owned(),
    };
    hide_addresses(&hide_values(&text))
}

/// `text` with every `find` replaced, whatever the case. Falls back to the exact spelling when
/// lowercasing changes a length, which would put the indices out of step with the original.
fn replace_ignoring_case(text: &str, find: &str, with: &str) -> String {
    let lower = text.to_lowercase();
    let needle = find.to_lowercase();
    if needle.is_empty() || lower.len() != text.len() || needle.len() != find.len() {
        return text.replace(find, with);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&needle) {
        let start = at + found;
        out.push_str(&text[at..start]);
        out.push_str(with);
        at = start + needle.len();
    }
    out.push_str(&text[at..]);
    out
}

/// The value after each key that names the game's own bytes replaced by `<hidden>`.
fn hide_values(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let found = SECRET_KEYS
            .iter()
            .filter_map(|key| rest.find(key).map(|at| (at, *key)))
            .min_by_key(|(at, _)| *at);
        let Some((at, key)) = found else {
            out.push_str(rest);
            return out;
        };
        let after = at + key.len();
        out.push_str(&rest[..after]);
        let value = &rest[after..];
        let stop = value
            .find(|c: char| {
                c.is_whitespace() || matches!(c, ',' | ';' | ')' | ']' | '}' | '"' | '\'')
            })
            .unwrap_or(value.len());
        if stop > 0 {
            out.push_str("<hidden>");
        }
        rest = &value[stop..];
    }
}

/// Every `0x…` address and every run of hex digits replaced, apart from status codes.
fn hide_addresses(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        // A `0x…` address, unless it is an eight-digit status code.
        if chars[at] == '0'
            && at + 1 < chars.len()
            && (chars[at + 1] == 'x' || chars[at + 1] == 'X')
        {
            let mut end = at + 2;
            while end < chars.len() && chars[end].is_ascii_hexdigit() {
                end += 1;
            }
            let hex: String = chars[at + 2..end].iter().collect();
            if hex.len() >= 4 {
                if keeps_status(&hex) {
                    out.push_str(&format!("0x{hex}"));
                } else {
                    out.push_str("<address>");
                }
                at = end;
                continue;
            }
        }
        // Eight or more hex digits, with both a digit and a letter: a hash. A word of eight
        // letters that happen to be a–f is left alone, and so is a plain number.
        if chars[at].is_ascii_hexdigit() {
            let mut end = at;
            while end < chars.len() && chars[end].is_ascii_hexdigit() {
                end += 1;
            }
            let run: String = chars[at..end].iter().collect();
            let digits = run.chars().any(|c| c.is_ascii_digit());
            let letters = run.chars().any(|c| c.is_ascii_alphabetic());
            if run.len() >= 8 && digits && letters {
                out.push_str("<hash>");
            } else {
                out.push_str(&run);
            }
            at = end;
            continue;
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// Whether an eight-digit `0x…` is a status code worth keeping: an `NTSTATUS` (0xC…) or the
/// `HRESULT` a failed device call returns (0x8…), which say what went wrong.
fn keeps_status(hex: &str) -> bool {
    if hex.len() != 8 {
        return false;
    }
    let lower = hex.to_ascii_lowercase();
    ["c0", "c1", "80", "88", "e0", "d0"]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup<'a>(lines: &'a [String], home: Option<&'a str>) -> Setup<'a> {
        Setup {
            version: "0.1.0",
            language: "EN",
            summary: vec![
                ("Console", "series-s".to_owned()),
                ("DLSS", "performance".to_owned()),
            ],
            switches: "VICTORY_TEARING=0, VICTORY_TEXTURE_STAGE_MS=12",
            paths: vec![
                ("Game executable", r"C:\Users\Ann\Games\game_scarlett_master.exe"),
                ("Data folder", ""),
            ],
            status: "Ready to play",
            command: Some("powershell -File tools\\launch-all-inputs.ps1 -Console series-s"),
            lines,
            home,
        }
    }

    #[test]
    fn the_home_folder_becomes_the_variable_whatever_the_case() {
        assert_eq!(
            redact(r"C:\Users\Ann\Games\x.exe", Some(r"C:\Users\Ann")),
            r"%USERPROFILE%\Games\x.exe"
        );
        assert_eq!(
            redact(r"c:\users\ann\games\x.exe", Some(r"C:\Users\Ann")),
            r"%USERPROFILE%\games\x.exe"
        );
        assert_eq!(redact("nothing to hide", None), "nothing to hide");
    }

    #[test]
    fn a_shader_hash_and_an_address_go() {
        assert_eq!(
            redact("hash=9f2c1ab4d0e7f335 done", None),
            "hash=<hidden> done"
        );
        assert_eq!(
            redact("shader=1a2b3c4d, program=deadbeef01", None),
            "shader=<hidden>, program=<hidden>"
        );
        assert_eq!(redact("at 0x7ff612340000", None), "at <address>");
        assert_eq!(redact("9f2c1ab4d0e7f335", None), "<hash>");
    }

    #[test]
    fn the_status_codes_stay_because_they_say_what_went_wrong() {
        assert_eq!(
            redact("device removed: 0x887A0005", None),
            "device removed: 0x887A0005"
        );
        assert_eq!(
            redact("exit code 0xC0000409", None),
            "exit code 0xC0000409"
        );
        assert_eq!(redact("0x8007000E", None), "0x8007000E");
    }

    #[test]
    fn the_report_stays_inside_its_budget() {
        let many: Vec<String> = (0..80).map(|n| format!("line {n}")).collect();
        let report = for_a_bug_report(&setup(&many, Some(r"C:\Users\Ann")));
        let lines: Vec<&str> = report.lines().collect();
        assert!(
            lines.len() <= MAX_LINES,
            "{} lines, over the budget",
            lines.len()
        );
        assert!(report.contains("Output (last "), "the output is there");
        assert!(report.contains("line 79"), "the newest line is on top of the tail");
        assert!(report.contains("%USERPROFILE%\\Games"), "the home folder is gone");
        assert!(!report.contains("Ann\\Games"), "the player's name is gone");
        assert!(report.contains("Data folder: (the script's folder)"));
        assert!(report.contains("Switches: VICTORY_TEARING=0"));
    }

    #[test]
    fn one_long_line_is_cut_and_marked() {
        let long = vec!["x".repeat(500)];
        let report = for_a_bug_report(&setup(&long, None));
        let line = report.lines().last().unwrap();
        assert_eq!(line.chars().count(), MAX_LINE);
        assert!(line.ends_with('…'));
    }

    #[test]
    fn a_report_with_no_output_still_says_how_it_is_set_up() {
        let report = for_a_bug_report(&setup(&[], None));
        assert!(report.contains("Leonwenya 0.1.0"));
        assert!(report.contains("Console: series-s"));
        assert!(report.contains("Status: Ready to play"));
        assert!(!report.contains("Output (last"));
    }

    #[test]
    fn nothing_changed_is_said_in_words() {
        let mut plain = setup(&[], None);
        plain.switches = "";
        assert!(for_a_bug_report(&plain).contains("Switches: none changed"));
    }
}
