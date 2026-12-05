// SPDX-License-Identifier: GPL-3.0-or-later

//! What the launcher offers, from what exists: the one primary action (Build, Play, or Cancel
//! while something runs), whether it can be taken and why not, the secondary actions, and the
//! status line. Plain logic, from [`Facts`], so the tests cover every state.

/// What's done or running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Build,
    Play,
    /// Translate every shader the game ships into the cache, offline, without starting the game.
    Precompile,
}

impl Kind {
    /// The button's word.
    pub const fn verb(self) -> &'static str {
        match self {
            Self::Build => "Build",
            Self::Play => "Play",
            Self::Precompile => "Precompile",
        }
    }

    /// While it runs.
    pub const fn running(self) -> &'static str {
        match self {
            Self::Build => "Building the runtime",
            Self::Play => "Starting the game",
            Self::Precompile => "Precompiling the game's shaders",
        }
    }
}

/// An action the window offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Run(Kind),
    Cancel,
}

impl Action {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Run(kind) => kind.verb(),
            Self::Cancel => "Cancel",
        }
    }
}

/// How a finished command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub kind: Kind,
    /// Its exit code; none if it was stopped by a signal, or didn't start.
    pub code: Option<i32>,
    /// Whether it was cancelled.
    pub cancelled: bool,
    /// What it said last, or why it didn't start.
    pub words: Option<String>,
}

impl Outcome {
    pub fn succeeded(&self) -> bool {
        self.code == Some(0) && !self.cancelled
    }
}

/// What exists, as the launcher sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The game executable, as set; empty if not.
    pub game_exe: String,
    pub game_exe_exists: bool,
    /// Whether the built runtime (`target\release\victory.exe`) exists.
    pub victory_exists: bool,
    /// The runtime's file name, for the words.
    pub loader: String,
    /// What runs now.
    pub running: Option<Kind>,
    /// How the last command ended, if one has.
    pub last: Option<Outcome>,
    /// Whether this machine has AVX2, which the loader needs to write the title's call sites
    /// (`crates\victory-loader\src\write_sites.rs:116`) and therefore Play cannot do without.
    pub avx2: bool,
}

/// The empty state: nothing chosen, nothing built, nothing running. The one fact here that is
/// about the machine rather than about the repository is taken as met, so a caller that hasn't
/// probed doesn't claim the worst of a machine it hasn't looked at; [`crate::app`] sets it from
/// [`avx2`].
impl Default for Facts {
    fn default() -> Self {
        Self {
            game_exe: String::new(),
            game_exe_exists: false,
            victory_exists: false,
            loader: "victory.exe".to_owned(),
            running: None,
            last: None,
            avx2: true,
        }
    }
}

/// Whether this machine has AVX2, which [`Facts::avx2`] wants. The loader writes the title's call
/// sites with AVX-encoded stubs and refuses to start without it; saying so before Play is pressed
/// is better than a stop a second later.
pub fn avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

/// Why the primary action can't be taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    NoGameExe,
    GameExeMissing(String),
    /// The machine is too old to run the title at all.
    NoAvx2,
}

impl Blocked {
    /// Why, in words for the status line.
    pub fn words(&self) -> String {
        match self {
            Self::NoGameExe => {
                "Choose your game's executable on the Game files page to begin.".to_owned()
            }
            Self::GameExeMissing(path) => format!("There's no executable there: {path}"),
            Self::NoAvx2 => {
                "This processor has no AVX2, which the runtime needs to start the title. \
                 There is nothing to try here: the game can't run on this machine."
                    .to_owned()
            }
        }
    }

    /// The same, in the language the window is showing.
    pub fn words_in(&self, language: crate::config::Language) -> String {
        use crate::lang::{fill, t};
        match self {
            Self::NoGameExe => t(
                language,
                "Choose your game's executable on the Game files page to begin.",
            )
            .to_owned(),
            Self::GameExeMissing(path) => {
                fill(language, "There's no executable there: {}", &[path])
            }
            Self::NoAvx2 => t(
                language,
                "This processor has no AVX2, which the runtime needs to start the title. \
                 There is nothing to try here: the game can't run on this machine.",
            )
            .to_owned(),
        }
    }
}

/// The primary action: what it is, and why it can't be taken, if it can't.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Primary {
    pub action: Action,
    pub blocked: Option<Blocked>,
}

impl Primary {
    pub fn enabled(&self) -> bool {
        self.blocked.is_none()
    }
}

/// The primary action for these facts. A game that has no built runtime builds first; once the
/// runtime exists, Play is the one main action. Building again stays available beside it.
pub fn primary(facts: &Facts) -> Primary {
    let blocked = |action, why| Primary {
        action,
        blocked: Some(why),
    };
    let ready = |action| Primary {
        action,
        blocked: None,
    };
    if facts.running.is_some() {
        return ready(Action::Cancel);
    }
    let build = Action::Run(Kind::Build);
    let play = Action::Run(Kind::Play);
    if facts.game_exe.trim().is_empty() {
        return blocked(play, Blocked::NoGameExe);
    }
    if !facts.game_exe_exists {
        return blocked(
            play,
            Blocked::GameExeMissing(facts.game_exe.clone()),
        );
    }
    if !facts.avx2 {
        return blocked(play, Blocked::NoAvx2);
    }
    if facts.victory_exists {
        return ready(play);
    }
    ready(build)
}

/// The other actions offered beside the primary one, each with whether it can be taken.
pub fn secondary(facts: &Facts) -> Vec<(Action, bool)> {
    if facts.running.is_some() {
        return Vec::new();
    }
    let head = primary(facts);
    // Nothing beside a primary that cannot be taken: before the exe is set, Build is not
    // offered either — the first step is to point the launcher at the title.
    if head.blocked.is_some() {
        return Vec::new();
    }
    match head.action {
        Action::Run(Kind::Build) => Vec::new(),
        Action::Run(Kind::Precompile) => Vec::new(),
        Action::Run(Kind::Play) => vec![(Action::Run(Kind::Build), true)],
        Action::Cancel => Vec::new(),
    }
}

/// The status line's kind: a status chip's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Waiting,
    Running,
    Passed,
    Info,
    Failed,
}

/// The status line: its tone, the chip's word, and the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    pub tone: Tone,
    pub word: &'static str,
    pub text: String,
}

/// The status line for these facts, with what's under way while something runs, in the language
/// the window is showing ([`crate::lang`]).
pub fn status(facts: &Facts, under_way: Option<&str>, language: crate::config::Language) -> StatusLine {
    use crate::lang::{fill, t};
    let line = |tone, word, text: String| StatusLine { tone, word, text };
    if let Some(kind) = facts.running {
        let what = t(language, kind.running());
        let text = match under_way {
            Some(stage) => fill(language, "{}: {}", &[what, stage]),
            None => fill(language, "{}…", &[what]),
        };
        return line(Tone::Running, t(language, "Running"), text);
    }
    if let Some(last) = &facts.last {
        if last.cancelled {
            return line(
                Tone::Info,
                t(language, "Stopped"),
                fill(language, "{} was cancelled.", &[t(language, last.kind.verb())]),
            );
        }
        if !last.succeeded() {
            let how = match last.code {
                Some(code) => fill(language, "exit code {}", &[&code.to_string()]),
                None => t(language, "it didn't run").to_owned(),
            };
            let words = last
                .words
                .as_deref()
                .map(|words| format!(": {words}"))
                .unwrap_or_default();
            let what = match last.kind {
                Kind::Play => t(language, "The launcher script"),
                Kind::Precompile => t(language, "Precompile"),
                kind => t(language, kind.verb()),
            };
            return line(
                Tone::Failed,
                t(language, "Failed"),
                format!("{} ({how}){words}", fill(language, "{} failed", &[what])),
            );
        }
    }
    let primary = primary(facts);
    if let Some(blocked) = &primary.blocked {
        return line(
            Tone::Waiting,
            t(language, "Setup"),
            blocked.words_in(language),        );
    }
    match primary.action {
        Action::Run(Kind::Build) => line(
            Tone::Waiting,
            t(language, "Build first"),
            t(language, "The runtime isn't built yet. Build it, then play.").to_owned(),
        ),
        Action::Run(Kind::Play) => line(
            Tone::Passed,
            t(language, "Ready"),
            fill(language, "Ready to play {}", &[&facts.game_exe]),
        ),
        Action::Run(Kind::Precompile) => line(
            Tone::Waiting,
            t(language, "Setup"),
            t(language, "Precompile the game's shaders before the first run.").to_owned(),
        ),
        Action::Cancel => line(Tone::Running, t(language, "Running"), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Facts {
        Facts {
            game_exe: "G:\\Games\\game_scarlett_master.exe".to_owned(),
            game_exe_exists: true,
            loader: "victory.exe".to_owned(),
            ..Facts::default()
        }
    }

    #[test]
    fn nothing_set_asks_for_the_executable() {
        let facts = Facts::default();
        let primary = primary(&facts);
        assert_eq!(primary.action, Action::Run(Kind::Play));
        assert_eq!(primary.blocked, Some(Blocked::NoGameExe));
        assert!(!primary.enabled());
        let status = status(&facts, None, crate::config::Language::En);
        assert_eq!(status.tone, Tone::Waiting);
        assert!(status.text.contains("executable"));
        assert!(secondary(&facts).is_empty());
    }

    #[test]
    fn a_missing_executable_says_so() {
        let facts = Facts {
            game_exe_exists: false,
            ..fresh()
        };
        assert_eq!(
            primary(&facts).blocked,
            Some(Blocked::GameExeMissing(
                "G:\\Games\\game_scarlett_master.exe".to_owned()
            ))
        );
    }

    #[test]
    fn no_runtime_builds_first() {
        let facts = fresh();
        assert_eq!(primary(&facts), Primary {
            action: Action::Run(Kind::Build),
            blocked: None
        });
        assert!(secondary(&facts).is_empty());
        assert_eq!(status(&facts, None, crate::config::Language::En).word, "Build first");
    }

    #[test]
    fn a_built_runtime_plays_and_can_rebuild() {
        let facts = Facts {
            victory_exists: true,
            ..fresh()
        };
        assert_eq!(primary(&facts).action, Action::Run(Kind::Play));
        assert!(primary(&facts).enabled());
        assert_eq!(secondary(&facts), vec![(Action::Run(Kind::Build), true)]);
        assert_eq!(status(&facts, None, crate::config::Language::En).tone, Tone::Passed);
    }

    #[test]
    fn a_machine_without_avx2_is_told_before_play_is_pressed() {
        let facts = Facts {
            victory_exists: true,
            avx2: false,
            ..fresh()
        };
        assert_eq!(primary(&facts).blocked, Some(Blocked::NoAvx2));
        assert!(!primary(&facts).enabled());
        assert!(secondary(&facts).is_empty());
        let english = status(&facts, None, crate::config::Language::En);
        assert_eq!(english.tone, Tone::Waiting);
        assert!(english.text.contains("AVX2"), "{}", english.text);
        let chinese = status(&facts, None, crate::config::Language::Zh);
        assert!(chinese.text.contains("AVX2"), "{}", chinese.text);
        assert!(
            !chinese.text.is_ascii(),
            "the Chinese line is Chinese: {}",
            chinese.text
        );
    }

    #[test]
    fn while_running_the_one_action_is_cancel() {
        let facts = Facts {
            running: Some(Kind::Build),
            ..fresh()
        };
        assert_eq!(primary(&facts).action, Action::Cancel);
        assert!(primary(&facts).enabled());
        assert!(secondary(&facts).is_empty());
        let status = status(&facts, Some("Compiling victory"), crate::config::Language::En);
        assert_eq!(status.tone, Tone::Running);
        assert_eq!(status.text, "Building the runtime: Compiling victory");
        assert_eq!(Action::Cancel.label(), "Cancel");
    }

    #[test]
    fn a_failure_shows_its_code_and_last_words_until_the_next_run() {
        let facts = Facts {
            last: Some(Outcome {
                kind: Kind::Build,
                code: Some(1),
                cancelled: false,
                words: Some("error: could not compile".to_owned()),
            }),
            ..fresh()
        };
        let line = status(&facts, None, crate::config::Language::En);
        assert_eq!(line.tone, Tone::Failed);
        assert_eq!(
            line.text,
            "Build failed (exit code 1): error: could not compile"
        );
        assert!(primary(&facts).enabled());
        let cancelled = Facts {
            last: Some(Outcome {
                kind: Kind::Play,
                code: None,
                cancelled: true,
                words: None,
            }),
            ..fresh()
        };
        assert_eq!(status(&cancelled, None, crate::config::Language::En).word, "Stopped");
    }
}
