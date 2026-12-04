// SPDX-License-Identifier: GPL-3.0-or-later

//! The command lines the launcher runs: build the native runtime with Cargo, and start the game
//! through `tools\launch-all-inputs.ps1` with the chosen console, DLSS mode, resolution, level of
//! detail and switches. The script owns every `VICTORY_*` value; the launcher only passes its
//! arguments, so the two never drift apart.

use crate::config::{Detail, Settings, Sharpen};

/// Which system the commands are for. The runtime runs on Windows; Linux is only a stand-in for
/// the command-shape tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Linux,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// The shell that runs the PowerShell launcher script.
    pub const fn shell(self) -> &'static str {
        match self {
            Self::Windows => "powershell.exe",
            Self::Linux => "pwsh",
        }
    }

    fn separator(self) -> char {
        match self {
            Self::Windows => '\\',
            Self::Linux => '/',
        }
    }

    pub fn join(self, folder: &str, name: &str) -> String {
        let separator = self.separator();
        if folder.ends_with(separator) || (self == Self::Windows && folder.ends_with('/')) {
            format!("{folder}{name}")
        } else {
            format!("{folder}{separator}{name}")
        }
    }
}

/// A command to run: the program, its arguments, the environment it adds, and where it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: String,
}

impl Command {
    /// As a shell would show it, for the log: each part quoted where it has a space.
    pub fn display(&self) -> String {
        let quote = |part: &str| {
            if part.is_empty() || part.contains(char::is_whitespace) {
                format!("\"{part}\"")
            } else {
                part.to_owned()
            }
        };
        let env = self
            .env
            .iter()
            .map(|(name, value)| format!("{name}={} ", quote(value)));
        env.chain(std::iter::once(quote(&self.program)))
            .chain(self.args.iter().map(|arg| format!(" {}", quote(arg))))
            .collect()
    }
}

/// What's needed and missing to make a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The game's executable isn't set.
    GameExe,
}

/// Builds the runtime: `cargo build --release --locked -p victory`, in the repository.
pub fn build(_platform: Platform, repo: &str) -> Command {
    Command {
        program: "cargo".to_owned(),
        args: ["build", "--release", "--locked", "-p", "victory"]
            .iter()
            .map(|arg| (*arg).to_owned())
            .collect(),
        env: Vec::new(),
        cwd: repo.to_owned(),
    }
}

/// Starts the game: `powershell -NoProfile -ExecutionPolicy Bypass -File
/// tools\launch-all-inputs.ps1 …` with the settings as arguments. `-Detail custom` also passes the
/// three numbers; the presets leave them to the script. Every value the script needs is explicit,
/// so a stale menu file can't override it (the script rewrites that menu before it starts).
pub fn play(platform: Platform, repo: &str, settings: &Settings) -> Result<Command, Missing> {
    if settings.game_exe.trim().is_empty() {
        return Err(Missing::GameExe);
    }
    let mut args = vec![
        "-NoProfile".to_owned(),
        "-NonInteractive".to_owned(),
        "-ExecutionPolicy".to_owned(),
        "Bypass".to_owned(),
        "-File".to_owned(),
        platform.join(repo, "tools\\launch-all-inputs.ps1"),
        "-GameExe".to_owned(),
        settings.game_exe.trim().to_owned(),
        "-Console".to_owned(),
        settings.console.arg().to_owned(),
        "-Dlss".to_owned(),
        settings.dlss.arg().to_owned(),
        "-Res".to_owned(),
        settings.res.arg().to_owned(),
        "-Detail".to_owned(),
        settings.detail.arg().to_owned(),
        "-InputMode".to_owned(),
        settings.input.arg().to_owned(),
    ];
    let data = settings.data_dir.trim();
    if !data.is_empty() {
        args.extend(["-DataDir".to_owned(), data.to_owned()]);
    }
    let cache = settings.cache_dir.trim();
    if !cache.is_empty() {
        args.extend(["-CacheDir".to_owned(), cache.to_owned()]);
    }
    if settings.detail == Detail::Custom {
        args.extend([
            "-LodScale".to_owned(),
            settings.lod_scale.trim().to_owned(),
            "-SmallCull".to_owned(),
            settings.small_cull.trim().to_owned(),
            "-VehicleLodBias".to_owned(),
            settings.vehicle_lod.trim().to_owned(),
        ]);
    }
    if settings.sharpen != Sharpen::Off {
        args.extend(["-Sharpen".to_owned(), settings.sharpen.arg().to_owned()]);
    }
    if settings.every {
        args.push("-Every".to_owned());
    }
    if settings.gamepad_log {
        args.push("-GamepadLog".to_owned());
    }
    Ok(Command {
        program: platform.shell().to_owned(),
        args,
        env: Vec::new(),
        cwd: repo.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Console, Dlss, InputMode, Res};

    fn settings() -> Settings {
        Settings {
            game_exe: "G:\\Games\\game_scarlett_master.exe".to_owned(),
            ..Settings::default()
        }
    }

    fn strings(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn build_runs_cargo_in_the_repository() {
        let command = build(Platform::Windows, "C:\\src\\Victory");
        assert_eq!(command.program, "cargo");
        assert_eq!(
            command.args,
            strings(&["build", "--release", "--locked", "-p", "victory"])
        );
        assert_eq!(command.cwd, "C:\\src\\Victory");
        assert!(command.env.is_empty());
    }

    #[test]
    fn play_passes_the_console_dlss_and_detail() {
        let settings = Settings {
            console: Console::SeriesX,
            dlss: Dlss::Balanced,
            res: Res::R1080to1440,
            detail: Detail::Hydra,
            ..settings()
        };
        let command = play(Platform::Windows, "C:\\src\\Victory", &settings).unwrap();
        assert_eq!(command.program, "powershell.exe");
        assert_eq!(command.args[5], "C:\\src\\Victory\\tools\\launch-all-inputs.ps1");
        let args = &command.args[6..];
        assert!(args.windows(2).any(|pair| pair == ["-Console", "series-x"]));
        assert!(args.windows(2).any(|pair| pair == ["-Dlss", "balanced"]));
        assert!(args.windows(2).any(|pair| pair == ["-Res", "1080to1440"]));
        assert!(args.windows(2).any(|pair| pair == ["-Detail", "hydra"]));
        assert!(args.windows(2).any(|pair| pair == ["-InputMode", "coexist"]));
        assert_eq!(command.cwd, "C:\\src\\Victory");
    }

    #[test]
    fn custom_detail_and_switches_are_passed() {
        let settings = Settings {
            detail: Detail::Custom,
            lod_scale: "0.4".to_owned(),
            small_cull: "3.0".to_owned(),
            vehicle_lod: "1.0".to_owned(),
            sharpen: Sharpen::Q050,
            input: InputMode::Native,
            every: true,
            gamepad_log: true,
            data_dir: "D:\\data".to_owned(),
            cache_dir: "D:\\cache".to_owned(),
            ..settings()
        };
        let command = play(Platform::Windows, "C:\\src", &settings).unwrap();
        let args = &command.args;
        for pair in [
            ["-LodScale", "0.4"],
            ["-SmallCull", "3.0"],
            ["-VehicleLodBias", "1.0"],
            ["-Sharpen", "0.5"],
            ["-InputMode", "native"],
            ["-DataDir", "D:\\data"],
            ["-CacheDir", "D:\\cache"],
        ] {
            assert!(
                args.windows(2).any(|window| window == pair),
                "missing {pair:?} in {args:?}"
            );
        }
        assert!(args.iter().any(|arg| arg == "-Every"));
        assert!(args.iter().any(|arg| arg == "-GamepadLog"));
    }

    #[test]
    fn presets_and_defaults_leave_custom_out() {
        let command = play(Platform::Windows, "C:\\src", &settings()).unwrap();
        let args = &command.args;
        assert!(!args.iter().any(|arg| arg == "-LodScale"));
        assert!(!args.iter().any(|arg| arg == "-Sharpen"));
        assert!(!args.iter().any(|arg| arg == "-Every"));
        assert!(!args.iter().any(|arg| arg == "-GamepadLog"));
        assert_eq!(
            play(Platform::Windows, "C:\\src", &Settings::default()),
            Err(Missing::GameExe)
        );
    }

    #[test]
    fn paths_join_as_each_system_does() {
        assert_eq!(Platform::Windows.join("C:\\a", "b"), "C:\\a\\b");
        assert_eq!(Platform::Windows.join("C:\\", "b"), "C:\\b");
        assert_eq!(Platform::Linux.join("/a/", "b"), "/a/b");
        assert_eq!(Platform::Linux.shell(), "pwsh");
        let command = play(Platform::Windows, "C:\\src", &settings()).unwrap();
        assert!(command.display().starts_with("powershell.exe -NoProfile"));
        assert!(command.display().contains("game_scarlett_master.exe"));
    }
}
