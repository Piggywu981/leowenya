// SPDX-License-Identifier: GPL-3.0-or-later

//! The command lines the launcher runs: build the native runtime with Cargo, start the game
//! through `tools\launch-all-inputs.ps1` with the chosen console, DLSS mode, resolution, level of
//! detail and switches, and pre-translate shaders offline. The script owns every `VICTORY_*`
//! default; the launcher passes its arguments, and the switches the player changed as the script's
//! `-Set`, so the two never drift apart.

use crate::config::{Detail, Settings, Sharpen};
use std::path::Path;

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
    let set = crate::switches::set_text(&settings.overrides);
    if !set.is_empty() {
        args.extend(["-Set".to_owned(), set]);
    }
    // What a call to a console function we haven't written does. Left out entirely when the
    // player hasn't chosen, so the script's own policy stands.
    if let Some(policy) = settings.unimplemented.arg() {
        args.extend(["-Unimplemented".to_owned(), policy.to_owned()]);
    }
    Ok(Command {
        program: platform.shell().to_owned(),
        args,
        env: Vec::new(),
        cwd: repo.to_owned(),
    })
}

/// Translates every shader the game ships into the shader cache without starting it:
/// `target\release\victory.exe translate <game folder> --pipelines`, in the game's own folder, with
/// the cache folder Play uses as `VICTORY_CACHE_DIR` so both fill and read the same one. The
/// translation is the same work the first load would do, done once, up front (`apps/victory/src/
/// translate.rs` walks the folder); `--pipelines` also builds the host pipelines. Nothing of the
/// game runs, and nothing is written inside the repository.
///
/// Two of `translate`'s own options are passed when the player asks for them: `--validate` checks
/// every emitted shader with `dxil.dll`'s validator (slower, and worth it before reporting a
/// shader fault), and `--jobs` says how many threads to use.
pub fn precompile(platform: Platform, repo: &str, settings: &Settings) -> Result<Command, Missing> {
    let exe = settings.game_exe.trim();
    if exe.is_empty() {
        return Err(Missing::GameExe);
    }
    let folder = Path::new(exe)
        .parent()
        .map(|parent| parent.display().to_string())
        .unwrap_or_else(|| exe.to_owned());
    let mut env = Vec::new();
    let cache = settings.cache_dir.trim();
    if !cache.is_empty() {
        env.push(("VICTORY_CACHE_DIR".to_owned(), cache.to_owned()));
    }
    let mut args = vec!["translate".to_owned(), folder.clone(), "--pipelines".to_owned()];
    if settings.validate_shaders {
        args.push("--validate".to_owned());
    }
    if let Some(jobs) = jobs(settings) {
        args.extend(["--jobs".to_owned(), jobs.to_string()]);
    }
    Ok(Command {
        program: platform.join(repo, "target\\release\\victory.exe"),
        args,
        env,
        cwd: folder,
    })
}

/// The worker threads asked for, if a whole number above 0 is set: anything else is left to
/// `translate`, which uses every logical core.
pub fn jobs(settings: &Settings) -> Option<u32> {
    settings
        .translate_jobs
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|jobs| *jobs > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Console, Dlss, InputMode, Res, Unimplemented};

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
    fn changed_switches_are_passed_as_one_set_argument() {
        let mut chosen = settings();
        chosen
            .overrides
            .insert("VICTORY_TEARING".to_owned(), "0".to_owned());
        chosen
            .overrides
            .insert("VICTORY_TEXTURE_STAGE_MS".to_owned(), "12".to_owned());
        let command = play(Platform::Windows, "C:\\src", &chosen).unwrap();
        let at = command.args.iter().position(|arg| arg == "-Set").unwrap();
        assert_eq!(
            command.args[at + 1],
            "VICTORY_TEARING=0;VICTORY_TEXTURE_STAGE_MS=12"
        );
        assert!(!play(Platform::Windows, "C:\\src", &settings())
            .unwrap()
            .args
            .contains(&"-Set".to_owned()));
    }

    #[test]
    fn precompile_translates_the_game_folder_into_the_plays_cache() {
        let chosen = Settings {
            cache_dir: "D:\\cache".to_owned(),
            ..settings()
        };
        let command = precompile(Platform::Windows, "C:\\src", &chosen).unwrap();
        assert_eq!(command.program, "C:\\src\\target\\release\\victory.exe");
        assert_eq!(
            command.args,
            vec![
                "translate".to_owned(),
                "G:\\Games".to_owned(),
                "--pipelines".to_owned(),
            ]
        );
        assert_eq!(
            command.env,
            vec![(
                "VICTORY_CACHE_DIR".to_owned(),
                "D:\\cache".to_owned()
            )]
        );
        assert_eq!(command.cwd, "G:\\Games");
        assert!(command.display().contains("--pipelines"));
    }

    #[test]
    fn the_import_policy_is_passed_only_when_chosen() {
        let mut chosen = settings();
        chosen.unimplemented = Unimplemented::Zero;
        let command = play(Platform::Windows, "C:\\src", &chosen).unwrap();
        let at = command.args.iter().position(|arg| arg == "-Unimplemented").unwrap();
        assert_eq!(command.args[at + 1], "zero");
        chosen.unimplemented = Unimplemented::Trap;
        let command = play(Platform::Windows, "C:\\src", &chosen).unwrap();
        let at = command.args.iter().position(|arg| arg == "-Unimplemented").unwrap();
        assert_eq!(command.args[at + 1], "trap");
        assert!(!play(Platform::Windows, "C:\\src", &settings())
            .unwrap()
            .args
            .contains(&"-Unimplemented".to_owned()));
    }

    #[test]
    fn validation_and_jobs_are_passed_to_translate() {
        let chosen = Settings {
            validate_shaders: true,
            translate_jobs: "6".to_owned(),
            ..settings()
        };
        let command = precompile(Platform::Windows, "C:\\src", &chosen).unwrap();
        assert_eq!(
            command.args,
            vec![
                "translate".to_owned(),
                "G:\\Games".to_owned(),
                "--pipelines".to_owned(),
                "--validate".to_owned(),
                "--jobs".to_owned(),
                "6".to_owned(),
            ]
        );
        // Something that isn't a positive whole number is left to translate, which uses every core.
        for nonsense in ["", "0", "-2", "all", "  "] {
            let chosen = Settings {
                translate_jobs: nonsense.to_owned(),
                ..settings()
            };
            assert!(
                !precompile(Platform::Windows, "C:\\src", &chosen)
                    .unwrap()
                    .args
                    .contains(&"--jobs".to_owned()),
                "{nonsense:?} should not pass --jobs"
            );
        }
    }

    #[test]
    fn precompile_without_a_cache_folder_leaves_the_variable_alone() {
        let mut chosen = settings();
        chosen.cache_dir = String::new();
        let command = precompile(Platform::Windows, "C:\\src", &chosen).unwrap();
        assert!(command.env.is_empty());
        assert_eq!(
            precompile(Platform::Windows, "C:\\src", &Settings::default()),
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
