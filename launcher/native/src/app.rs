// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's window: a sidebar with six pages (Play, Game files, Performance, Switches,
//! Diagnostics, Build), the language and light/dark pills in the header bar, and the commands run
//! from it. The look is [`ui`]'s; the business end is `commands.rs` — build the runtime, or start
//! the game with the chosen console, DLSS mode, resolution and level of detail, plus any switch the
//! player changed on the Switches page. Every word the window shows goes through [`crate::lang`],
//! which hands back the English as written or its Chinese row.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named};
use iced::widget::image;
use iced::{Size, Subscription, Task};

use crate::backdrop::{self, Backdrop, Key};
use crate::scene::{self, Picture};
use crate::ui::chrome::Corners;
use crate::ui::tokens::window as decorations;

use crate::commands::{self, Command, Missing, Platform};
use crate::config::{
    self, Console, Dlss, Detail, InputMode, Language, Res, Settings, Shade, Sharpen, Unimplemented,
};
use crate::lang::t;
use crate::output::Tracker;
use crate::process;
use crate::state::{self, Action, Facts, Kind, Outcome, Tone};
use crate::ui::chrome::header;
use crate::ui::settings::{group, row};
use crate::ui::text;
use crate::ui::theme::{Emphasis, Frame, Status};
use crate::ui::tokens::{Mode, Palette, Surface, size, space};
use crate::ui::widget::{Column, Row, column, container, row as across};
use crate::ui::window::{Chrome, ChromeMessage, FrameSetting};
use crate::ui::{
    Center, Element, Fill, Ink, Theme, button, choice, form, loader, navigation,
    scroll_area, status, switch, text_field, toggle_group,
};

/// The launcher's version, from its Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The window's size when it opens, and the least it takes.
pub const SIZE: Size = Size::new(980.0, 680.0);
pub const LEAST: Size = Size::new(420.0, 480.0);

/// How many of the output's last lines the Play page shows.
const SHOWN_LINES: usize = 200;

/// The Play page's mark letter size, in pixels.
const MARK_SIZE: f32 = 56.0;

/// The mark on the Play page: a letter in type, so the repository stays text-only
/// (`docs/asset-policy.md`); no image asset is committed.
fn mark<'a>() -> Element<'a, Message> {
    container(text::title("L").size(MARK_SIZE))
        .width(96)
        .height(96)
        .center_x(Fill)
        .center_y(Fill)
        .into()
}

/// The pages, in the sidebar's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Play,
    GameFiles,
    Performance,
    Switches,
    Build,
    Diagnostics,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Play,
        Self::GameFiles,
        Self::Performance,
        Self::Switches,
        Self::Build,
        Self::Diagnostics,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::Play => "Play",
            Self::GameFiles => "Game files",
            Self::Performance => "Performance",
            Self::Switches => "Switches",
            Self::Diagnostics => "Diagnostics",
            Self::Build => "Build",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|page| *page == self).unwrap_or(0)
    }

    pub fn step(self, forwards: bool) -> Self {
        let count = Self::ALL.len();
        let at = self.index();
        Self::ALL[if forwards {
            (at + 1) % count
        } else {
            (at + count - 1) % count
        }]
    }
}

/// One of the paths the settings name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// The title's own executable (a file, not a folder).
    GameExe,
    DataDir,
    CacheDir,
}

#[derive(Debug, Clone)]
pub enum Message {
    Chrome(ChromeMessage),
    Show(Page),
    Step(bool),
    Shade(Shade),
    ToggleShade,
    /// English or Chinese, from the header's pill.
    Language(Language),
    /// Put every setting back to the launcher's own defaults, keeping the three paths.
    Defaults,
    /// Text typed into a path field.
    Folder(Folder, String),
    /// Browse for a path.
    Pick(Folder),
    Picked(Folder, Option<PathBuf>),
    Console(Console),
    Dlss(Dlss),
    Res(Res),
    Detail(Detail),
    LodScale(String),
    SmallCull(String),
    VehicleLod(String),
    Sharpen(Sharpen),
    Input(InputMode),
    Every(bool),
    GamepadLog(bool),
    /// Text typed into the Switches page's search box.
    SwitchSearch(String),
    /// A switch's value: empty puts it back on the script's own value.
    Override(String, String),
    /// One of the Performance page's presets, by its place in [`crate::switches::PRESETS`].
    Preset(usize),
    /// Put every changed switch back to what the script passes.
    ResetOverrides,
    /// Check every shader the precompile emits with `dxil.dll`'s validator.
    ValidateShaders(bool),
    /// The precompile's worker threads, as typed.
    TranslateJobs(String),
    /// What a call to a console function we haven't written does.
    Unimplemented(Unimplemented),
    /// Put the settings, the paths and the last lines of output on the clipboard, redacted,
    /// for a bug report.
    CopyReport,
    /// Which video card Windows named, once, when the window opened.
    CardFound(Option<String>),
    /// One of [`crate::cards::PROFILES`], by its place in the table.
    Profile(usize),
    Act(Action),
    Process(process::Event),
    Scale(f32),
    SceneTick(Instant),
    SceneReady(Key, Option<Picture>),
    SceneFrame(Instant),
}

/// A command under way.
#[derive(Debug, Clone)]
pub struct Running {
    pub kind: Kind,
    pub command: Command,
    pub pid: Option<u32>,
    pub tracker: Tracker,
    pub cancelled: bool,
}

/// What exists on disk, as last looked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OnDisk {
    pub game_exe: bool,
    pub victory: bool,
}

/// The launcher's state.
pub struct Launcher {
    pub repo: Result<PathBuf, String>,
    pub platform: Platform,
    pub settings_path: Option<PathBuf>,
    pub settings: Settings,
    pub note: Option<String>,
    pub page: Page,
    pub chrome: Chrome,
    pub disk: OnDisk,
    pub running: Option<Running>,
    pub last: Option<(Outcome, Command, Tracker)>,
    pub backdrop: Backdrop,
    pub synchronous: bool,
    pub scale: f32,
    /// What the Switches page's search box holds.
    pub search: String,
    /// The video card Windows named when the window opened, if it named one.
    pub card: Option<String>,
    veils: Vec<(&'static str, image::Handle)>,
}

pub const COLUMN_PAD: f32 = space::XXL;
pub const COLUMN_CONTENT: f32 = 420.0;

impl Launcher {
    pub fn new(
        repo: Result<PathBuf, String>,
        settings_path: Option<PathBuf>,
        frame: FrameSetting,
    ) -> Self {
        let loaded = settings_path
            .as_deref()
            .map_or(config::Loaded::Missing, config::load);
        let mut launcher = Self {
            repo,
            platform: Platform::current(),
            settings_path,
            settings: loaded.settings(),
            note: loaded.note(),
            page: Page::Play,
            chrome: Chrome::new(SIZE, frame),
            disk: OnDisk::default(),
            running: None,
            last: None,
            backdrop: Backdrop::default(),
            synchronous: false,
            scale: 1.0,
            search: String::new(),
            card: None,
            veils: Palette::ALL
                .iter()
                .map(|palette| {
                    let picture = crate::scene::veil(palette.veil());
                    (
                        palette.name,
                        image::Handle::from_rgba(picture.width, picture.height, picture.rgba),
                    )
                })
                .collect(),
        };
        launcher.refresh();
        let wanted = launcher.scene_wanted();
        launcher.backdrop.want(wanted, Instant::now());
        launcher
    }

    pub fn page_size(&self) -> Size {
        let window = self.chrome.size();
        let inset = if self.chrome.corners() == Corners::Square {
            0.0
        } else {
            decorations::BORDER
        };
        let sidebar = if self.chrome.folded() {
            0.0
        } else {
            decorations::SIDEBAR_WIDTH + decorations::BORDER
        };
        Size::new(
            (window.width - 2.0 * inset - sidebar).max(0.0),
            (window.height - 2.0 * inset - decorations::BAR_HEIGHT).max(0.0),
        )
    }

    pub fn scene_wanted(&self) -> Vec<(Key, scene::Input)> {
        let page = self.page_size();
        let current = self.chosen_theme();
        let other = Theme::new(match self.settings.shade {
            Shade::Dark => Palette::SUNSET_LIGHT,
            Shade::Light => Palette::SUNSET_DARK,
        });
        [current, other]
            .into_iter()
            .map(|theme| {
                let input = scene::Input {
                    colors: scene::Colors::of(theme.palette()),
                    width: (page.width * self.scale).round() as u32,
                    height: (page.height * self.scale).round() as u32,
                    scale: self.scale,
                    corner: (self.chrome.corners() == Corners::Drawn)
                        .then_some(decorations::CORNER_RADIUS - decorations::BORDER),
                };
                (Key::of(&input, theme.name()), input)
            })
            .collect()
    }

    pub fn boot(
        repo: Result<PathBuf, String>,
        settings_path: Option<PathBuf>,
        frame: FrameSetting,
    ) -> (Self, Task<Message>) {
        let mut launcher = Self::new(repo, settings_path, frame);
        let scene = launcher.scene_next(Instant::now());
        (
            launcher,
            Task::batch([
                Chrome::boot().map(Message::Chrome),
                scene,
                crate::cards::ask().map(Message::CardFound),
            ]),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        let scene = self.scene_next(Instant::now());
        Task::batch([task, scene])
    }

    fn scene_next(&mut self, now: Instant) -> Task<Message> {
        self.backdrop.want(self.scene_wanted(), now);
        match self.backdrop.schedule(now) {
            Some(delay) => wait(delay),
            None => Task::none(),
        }
    }

    fn generate_scene(&mut self, now: Instant) -> Task<Message> {
        let generator = self.backdrop.generator;
        if self.synchronous {
            while let Some((key, input)) = self.backdrop.due(now) {
                self.backdrop.finished(key, generator(&input));
                if self.backdrop.schedule(now).is_none() {
                    break;
                }
            }
            return Task::none();
        }
        let Some((key, input)) = self.backdrop.due(now) else {
            return Task::none();
        };
        let (sender, receiver) = iced::futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = sender.send(generator(&input));
        });
        Task::perform(receiver, move |picture| {
            Message::SceneReady(key, picture.ok().flatten())
        })
    }

    /// Looks again at what exists: the game's executable and the built runtime.
    pub fn refresh(&mut self) {
        let game_exe = self.settings.game_exe.trim();
        let victory = self.repo.as_ref().is_ok_and(|repo| {
            repo.join("target").join("release").join("victory.exe").is_file()
        });
        self.disk = OnDisk {
            game_exe: !game_exe.is_empty() && Path::new(game_exe).is_file(),
            victory,
        };
    }

    pub fn facts(&self) -> Facts {
        Facts {
            game_exe: self.settings.game_exe.trim().to_owned(),
            game_exe_exists: self.disk.game_exe,
            victory_exists: self.disk.victory,
            loader: "victory.exe".to_owned(),
            running: self.running.as_ref().map(|running| running.kind),
            last: self.last.as_ref().map(|(outcome, ..)| outcome.clone()),
            avx2: state::avx2(),
        }
    }

    /// The settings, the paths and the last lines of output, redacted, for a bug report. The
    /// redaction is [`crate::report`]'s job; this only says what the report is made of.
    pub fn bug_report(&self) -> String {
        let settings = &self.settings;
        let facts = self.facts();
        let line = state::status(&facts, None, settings.language);
        let tracker = self
            .running
            .as_ref()
            .map(|running| &running.tracker)
            .or(self.last.as_ref().map(|(_, _, tracker)| tracker));
        let lines: Vec<String> = tracker
            .map(|tracker| tracker.lines.iter().cloned().collect())
            .unwrap_or_default();
        let command = self
            .running
            .as_ref()
            .map(|running| &running.command)
            .or(self.last.as_ref().map(|(_, command, _)| command))
            .filter(|command| !command.program.is_empty())
            .map(Command::display);
        let switches = crate::switches::set_text(&settings.overrides);
        let version = VERSION.to_owned();
        let yes_no = |on: bool| if on { "yes" } else { "no" }.to_owned();
        let summary = vec![
            ("Console", settings.console.arg().to_owned()),
            ("DLSS", settings.dlss.arg().to_owned()),
            ("Resolution", settings.res.arg().to_owned()),
            ("Detail", settings.detail.arg().to_owned()),
            ("Input", settings.input.arg().to_owned()),
            (
                "Missing imports",
                settings
                    .unimplemented
                    .arg()
                    .unwrap_or("the script's own policy")
                    .to_owned(),
            ),
            ("Every optimisation", yes_no(settings.every)),
            ("Gamepad log", yes_no(settings.gamepad_log)),
            ("Validate shaders", yes_no(settings.validate_shaders)),
        ];
        let paths = vec![
            ("Game executable", settings.game_exe.trim()),
            ("Data folder", settings.data_dir.trim()),
            ("Shader cache", settings.cache_dir.trim()),
        ];
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .ok();
        crate::report::for_a_bug_report(&crate::report::Setup {
            version: &version,
            language: settings.language.name(),
            summary,
            switches: &switches,
            paths,
            status: &line.text,
            command: command.as_deref(),
            lines: &lines,
            home: home.as_deref(),
        })
    }

    pub fn theme(&self) -> Theme {
        self.chrome.theme(self.chosen_theme())
    }

    pub fn chosen_theme(&self) -> Theme {
        Theme::new(match self.settings.shade {
            Shade::Dark => Palette::SUNSET_DARK,
            Shade::Light => Palette::SUNSET_LIGHT,
        })
    }

    fn set_shade(&mut self, shade: Shade) {
        if shade == self.settings.shade {
            return;
        }
        let before = self.chosen_theme();
        self.settings.shade = shade;
        self.chrome.theme_changed(before, Instant::now());
        self.save();
    }

    fn save(&mut self) {
        if let Some(path) = &self.settings_path
            && let Err(error) = config::save(path, &self.settings)
        {
            self.note = Some(format!("Settings couldn't be saved: {error}"));
        }
    }

    fn command(&self, kind: Kind) -> Result<Command, String> {
        let repo = self.repo.as_ref().map_err(Clone::clone)?;
        let repo = repo.display().to_string();
        let made = match kind {
            Kind::Build => Ok(commands::build(self.platform, &repo)),
            Kind::Play => commands::play(self.platform, &repo, &self.settings),
            Kind::Precompile => commands::precompile(self.platform, &repo, &self.settings),
        };
        made.map_err(|missing| match missing {
            Missing::GameExe => "Choose your game's executable on the Game files page.".to_owned(),
        })
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Chrome(message) => {
                let scale = match &message {
                    ChromeMessage::Opened(id) | ChromeMessage::Resized(id, _) => {
                        iced::window::scale_factor(*id).map(Message::Scale)
                    }
                    _ => Task::none(),
                };
                return Task::batch([self.chrome.update(message).map(Message::Chrome), scale]);
            }
            Message::Scale(scale) => {
                if scale > 0.0 {
                    self.scale = scale;
                }
            }
            Message::SceneTick(now) => return self.generate_scene(now),
            Message::SceneReady(key, picture) => self.backdrop.finished(key, picture),
            Message::SceneFrame(at) => self.backdrop.frame(at),
            Message::Show(page) => {
                self.page = page;
                self.chrome.show_page();
            }
            Message::Step(forwards) => {
                self.page = self.page.step(forwards);
                self.chrome.show_page();
            }
            Message::Shade(shade) => self.set_shade(shade),
            Message::ToggleShade => self.set_shade(match self.settings.shade {
                Shade::Dark => Shade::Light,
                Shade::Light => Shade::Dark,
            }),
            Message::Language(language) => {
                self.settings.language = language;
                self.save();
            }
            Message::Defaults => {
                // Everything back to what the launcher ships with, except where the player's own
                // files live: those are not defaults, they are their disk.
                let kept = (
                    self.settings.game_exe.clone(),
                    self.settings.data_dir.clone(),
                    self.settings.cache_dir.clone(),
                    self.settings.language,
                    self.settings.shade,
                );
                self.settings = Settings {
                    game_exe: kept.0,
                    data_dir: kept.1,
                    cache_dir: kept.2,
                    language: kept.3,
                    shade: kept.4,
                    ..Settings::default()
                };
                self.refresh();
                self.save();
            }
            Message::Folder(folder, value) => {
                *self.folder_mut(folder) = value;
                self.refresh();
                self.save();
            }
            Message::Pick(folder) => {
                let start = self.folder(folder).trim().to_owned();
                let title = match folder {
                    Folder::GameExe => "Choose your game's executable",
                    Folder::DataDir => "Choose the data folder",
                    Folder::CacheDir => "Choose the shader cache folder",
                };
                if folder == Folder::GameExe {
                    let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
                    if !start.is_empty()
                        && let Some(parent) = Path::new(&start).parent()
                    {
                        dialog = dialog.set_directory(parent);
                    }
                    return Task::perform(dialog.pick_file(), move |picked| {
                        Message::Picked(folder, picked.map(|handle| handle.path().to_path_buf()))
                    });
                }
                let mut dialog = rfd::AsyncFileDialog::new().set_title(title);
                if !start.is_empty() && Path::new(&start).is_dir() {
                    dialog = dialog.set_directory(&start);
                }
                return Task::perform(dialog.pick_folder(), move |picked| {
                    Message::Picked(folder, picked.map(|handle| handle.path().to_path_buf()))
                });
            }
            Message::Picked(folder, Some(path)) => {
                *self.folder_mut(folder) = path.display().to_string();
                self.refresh();
                self.save();
            }
            Message::Picked(_, None) => {}
            Message::Console(value) => {
                self.settings.console = value;
                self.save();
            }
            Message::Dlss(value) => {
                self.settings.dlss = value;
                self.save();
            }
            Message::Res(value) => {
                self.settings.res = value;
                self.save();
            }
            Message::Detail(value) => {
                self.settings.detail = value;
                self.save();
            }
            Message::LodScale(value) => {
                self.settings.lod_scale = value.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-').take(8).collect();
                self.save();
            }
            Message::SmallCull(value) => {
                self.settings.small_cull = value.chars().filter(|c| c.is_ascii_digit() || *c == '.').take(8).collect();
                self.save();
            }
            Message::VehicleLod(value) => {
                self.settings.vehicle_lod = value.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-').take(8).collect();
                self.save();
            }
            Message::Sharpen(value) => {
                self.settings.sharpen = value;
                self.save();
            }
            Message::Input(value) => {
                self.settings.input = value;
                self.save();
            }
            Message::Every(on) => {
                self.settings.every = on;
                self.save();
            }
            Message::GamepadLog(on) => {
                self.settings.gamepad_log = on;
                self.save();
            }
            Message::SwitchSearch(text) => self.search = text,
            Message::Override(name, value) => {
                let value = value.trim().to_owned();
                if value.is_empty() {
                    self.settings.overrides.remove(&name);
                } else {
                    self.settings.overrides.insert(name, value);
                }
                self.save();
            }
            Message::Preset(at) => {
                if let Some(preset) = crate::switches::PRESETS.get(at) {
                    crate::switches::apply(preset, &mut self.settings.overrides);
                    self.save();
                }
            }
            Message::ResetOverrides => {
                self.settings.overrides.clear();
                self.save();
            }
            Message::ValidateShaders(on) => {
                self.settings.validate_shaders = on;
                self.save();
            }
            Message::TranslateJobs(text) => {
                self.settings.translate_jobs = text
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(3)
                    .collect();
                self.save();
            }
            Message::Unimplemented(policy) => {
                self.settings.unimplemented = policy;
                self.save();
            }
            Message::CopyReport => {
                let text = self.bug_report();
                self.note = Some(
                    self.say("Copied. Paste it wherever you're reporting the problem.")
                        .to_owned(),
                );
                return iced::clipboard::write(text);
            }
            Message::CardFound(card) => self.card = card,
            Message::Profile(at) => {
                if let Some(profile) = crate::cards::profiles().get(at) {
                    self.settings.console = profile.console;
                    self.settings.dlss = profile.dlss;
                    self.settings.res = profile.res;
                    self.settings.detail = profile.detail;
                    self.settings.sharpen = profile.sharpen;
                    let done = crate::lang::fill(
                        self.settings.language,
                        "Set up for {}.",
                        &[profile.name],
                    );
                    self.note = Some(done);
                    self.save();
                }
            }
            Message::Act(Action::Cancel) => {
                if let Some(running) = &mut self.running {
                    running.cancelled = true;
                    if let Some(pid) = running.pid {
                        process::cancel(pid);
                    }
                }
            }
            Message::Act(Action::Run(kind)) => return self.start(kind),
            Message::Process(event) => self.follow(event),
        }
        Task::none()
    }

    fn folder(&self, folder: Folder) -> &str {
        match folder {
            Folder::GameExe => &self.settings.game_exe,
            Folder::DataDir => &self.settings.data_dir,
            Folder::CacheDir => &self.settings.cache_dir,
        }
    }

    fn folder_mut(&mut self, folder: Folder) -> &mut String {
        match folder {
            Folder::GameExe => &mut self.settings.game_exe,
            Folder::DataDir => &mut self.settings.data_dir,
            Folder::CacheDir => &mut self.settings.cache_dir,
        }
    }

    fn start(&mut self, kind: Kind) -> Task<Message> {
        if self.running.is_some() {
            return Task::none();
        }
        self.refresh();
        let command = match self.command(kind) {
            Ok(command) => command,
            Err(why) => {
                self.last = Some((
                    Outcome {
                        kind,
                        code: None,
                        cancelled: false,
                        words: Some(why),
                    },
                    Command {
                        program: String::new(),
                        args: Vec::new(),
                        env: Vec::new(),
                        cwd: String::new(),
                    },
                    Tracker::plain(),
                ));
                return Task::none();
            }
        };
        let tracker = Tracker::plain();
        let stream = process::run(&command);
        self.running = Some(Running {
            kind,
            command,
            pid: None,
            tracker,
            cancelled: false,
        });
        Task::run(stream, Message::Process)
    }

    pub fn follow(&mut self, event: process::Event) {
        let Some(running) = &mut self.running else {
            return;
        };
        let ended = match event {
            process::Event::Started(pid) => {
                running.pid = Some(pid);
                if running.cancelled {
                    process::cancel(pid);
                }
                None
            }
            process::Event::Line(line) => {
                running.tracker.feed(&line);
                None
            }
            process::Event::Exited(code) => Some((code, None)),
            process::Event::Failed(why) => Some((None, Some(why))),
        };
        let Some((code, why)) = ended else {
            return;
        };
        let Some(running) = self.running.take() else {
            return;
        };
        let succeeded = code == Some(0) && !running.cancelled;
        let outcome = Outcome {
            kind: running.kind,
            code,
            cancelled: running.cancelled,
            words: why.or_else(|| (!succeeded).then(|| running.tracker.last_words()).flatten()),
        };
        self.last = Some((outcome, running.command, running.tracker));
        self.refresh();
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. }
                if modifiers.control() && !modifiers.alt() =>
            {
                match key.as_ref() {
                    keyboard::Key::Named(Named::PageDown) => Some(Message::Step(true)),
                    keyboard::Key::Named(Named::PageUp) => Some(Message::Step(false)),
                    keyboard::Key::Character("l" | "L") => Some(Message::ToggleShade),
                    _ => None,
                }
            }
            _ => None,
        });
        let fading = if self.chrome.is_fading() {
            iced::window::frames().map(|at| Message::Chrome(ChromeMessage::Frame(at)))
        } else {
            Subscription::none()
        };
        let scene = if self.backdrop.is_fading() {
            iced::window::frames().map(Message::SceneFrame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            keys,
            Chrome::subscription().map(Message::Chrome),
            fading,
            scene,
        ])
    }

    pub fn view(&self) -> Element<'_, Message> {
        let shade = usize::from(self.settings.shade == Shade::Light);
        let pill = toggle_group(
            [
                t(self.settings.language, "Dark"),
                t(self.settings.language, "Light"),
            ],
            shade,
        )
        .pill(true)
        .on_choose(|at| Message::Shade(if at == 1 { Shade::Light } else { Shade::Dark }));
        // The language sits beside the shade, in the same pill: the two switches a window needs
        // before anything else can be read.
        let speech = toggle_group(
            [Language::En.name(), Language::Zh.name()],
            self.settings.language.index(),
        )
        .pill(true)
        .on_choose(|at| Message::Language(Language::from_index(at)));
        let bar = header()
            .start(text::brand("Leonwenya"))
            .end(across![speech, pill].spacing(space::S));
        let sidebar = navigation(
            Page::ALL
                .iter()
                .map(|page| t(self.settings.language, page.title())),
            Some(self.page.index()),
        )
        .on_choose(|at| Message::Show(Page::ALL[at]));
        let page = match self.page {
            Page::Play => self.play_page(),
            Page::GameFiles => self.game_files_page(),
            Page::Build => self.build_page(),
            Page::Diagnostics => self.diagnostics_page(),
            Page::Performance => self.performance_page(),
            Page::Switches => self.switches_page(),
        };
        let scrolled: Element<'_, Message> =
            scroll_area(container(page).padding(COLUMN_PAD).width(Fill)).into();
        let content = if self.page == Page::Play {
            let page = self.page_size();
            let layer = |shown: &backdrop::Shown, opacity: f32| -> Option<Element<'_, Message>> {
                let handle = shown.handle.clone()?;
                let size = backdrop::cover(shown.size, page);
                let picture = image(handle)
                    .width(size.width)
                    .height(size.height)
                    .content_fit(iced::ContentFit::Fill)
                    .opacity(opacity);
                Some(
                    container(picture)
                        .width(Fill)
                        .height(Fill)
                        .align_x(iced::alignment::Horizontal::Right)
                        .align_y(iced::alignment::Vertical::Bottom)
                        .clip(true)
                        .into(),
                )
            };
            let (previous, shown) = self.backdrop.layers();
            let mut layers: Vec<Element<'_, Message>> = Vec::new();
            layers.extend(previous.and_then(|previous| layer(previous, 1.0)));
            layers.extend(shown.and_then(|(shown, at)| layer(shown, at)));
            if !layers.is_empty() {
                let veil = |palette: &Palette, opacity: f32| -> Option<Element<'_, Message>> {
                    let (_, handle) = self.veils.iter().find(|(name, _)| *name == palette.name)?;
                    Some(
                        image(handle.clone())
                            .width(Fill)
                            .height(Fill)
                            .content_fit(iced::ContentFit::Fill)
                            .filter_method(image::FilterMethod::Linear)
                            .opacity(opacity)
                            .into(),
                    )
                };
                let chosen = self.chosen_theme();
                match self.chrome.theme_fade() {
                    Some((from, share)) => {
                        layers.extend(veil(from.palette(), 1.0 - share));
                        layers.extend(veil(chosen.palette(), share));
                    }
                    None => layers.extend(veil(chosen.palette(), 1.0)),
                }
            }
            layers.push(scrolled);
            iced::widget::Stack::with_children(layers).into()
        } else {
            scrolled
        };
        crate::ui::focus::scope(self.chrome.view(
            bar,
            Some(sidebar.into()),
            content,
            Message::Chrome,
        ))
        .into()
    }

    fn page_title<'a>(&self, words: &'a str) -> Element<'a, Message> {
        text::heading(words).into()
    }

    /// The word to show: the English as written, or its Chinese row ([`crate::lang`]).
    fn say(&self, english: &'static str) -> &'static str {
        t(self.settings.language, english)
    }

    fn play_page(&self) -> Element<'_, Message> {
        let facts = self.facts();
        let running = self.running.as_ref();
        let tracker = running
            .map(|running| &running.tracker)
            .or(self.last.as_ref().map(|(_, _, tracker)| tracker));
        let under_way = running.and_then(|running| running.tracker.stage());
        let line = state::status(&facts, under_way.as_deref(), self.settings.language);
        let version = VERSION.to_string();
        let identity = across![
            mark(),
            column![
                text::title("Leonwenya"),
                text::meta(crate::lang::fill(
                    self.settings.language,
                    "Launcher {}",
                    &[&version],
                )),
                text::meta(crate::lang::fill(
                    self.settings.language,
                    "{} · {} DLSS · {} detail",
                    &[
                        self.settings.console.arg(),
                        self.settings.dlss.arg(),
                        self.settings.detail.arg(),
                    ],
                )),
            ]
            .spacing(space::XS),
        ]
        .spacing(space::XL)
        .align_y(Center);

        let tone = match line.tone {
            Tone::Waiting => Status::Waiting,
            Tone::Running => Status::Running,
            Tone::Passed => Status::Passed,
            Tone::Info => Status::Info,
            Tone::Failed => Status::Failed,
        };
        let status_line = across![
            status(tone, line.word),
            text::interface(line.text).class(match line.tone {
                Tone::Failed => Ink::Text,
                _ => Ink::Body,
            }),
        ]
        .spacing(space::L)
        .align_y(Center);

        let primary = state::primary(&facts);
        let mut actions = Row::new().spacing(space::L).align_y(Center);
        let main = button(self.say(primary.action.label()))
            .large()
            .emphasis(match primary.action {
                Action::Cancel => Emphasis::Danger,
                Action::Run(_) => Emphasis::Primary,
            })
            .on_press_maybe(primary.enabled().then_some(Message::Act(primary.action)));
        actions = actions.push(main);
        for (action, enabled) in state::secondary(&facts) {
            actions = actions.push(
                button(self.say(action.label()))
                    .large()
                    .on_press_maybe(enabled.then_some(Message::Act(action))),
            );
        }
        if running.is_some() {
            actions = actions.push(loader().size(size::LOADER_SMALL));
        }

        let mut column_content = Column::new()
            .spacing(space::XL)
            .width(Fill)
            .push(identity)
            .push(status_line)
            .push(actions);
        // A report of what the window is doing, for wherever the player is reporting a problem.
        // It is redacted on the way out (`crate::report`), so it can be pasted in public.
        column_content = column_content.push(
            across![
                button(self.say("Copy info for a bug report")).on_press(Message::CopyReport),
                text::meta(self.say(
                    "The settings, the paths and the last lines of output, with your folder \
                     named %USERPROFILE% and the game's own hashes taken out.",
                )),
            ]
            .spacing(space::M)
            .align_y(Center),
        );
        if let Some(note) = &self.note {
            column_content = column_content.push(text::meta(note.clone()));
        }
        if let Err(why) = &self.repo {
            column_content = column_content
                .push(text::interface(why.clone()).class(Ink::Accent(crate::ui::Accent::Red)));
        }
        let text_column = container(column_content).max_width(COLUMN_CONTENT);
        let bar: Option<Element<'_, Message>> = running.map(|_| crate::ui::progress::busy().into());
        let command = running
            .map(|running| &running.command)
            .or(self.last.as_ref().map(|(_, command, _)| command))
            .filter(|command| !command.program.is_empty());
        let bar_or_output = bar.is_some() || tracker.is_some();
        let mut surface = Column::new().spacing(space::M).width(Fill);
        if let Some(bar) = bar {
            surface = surface.push(bar);
        }
        if let Some(tracker) = tracker {
            let lines = tracker.lines.iter().rev().take(SHOWN_LINES).rev();
            let log = Column::with_children(
                lines.map(|line| text::meta(line.clone()).class(Ink::Body).into()),
            )
            .spacing(space::XXS)
            .width(Fill);
            surface = surface.push(text::label(self.say("Output")));
            if let Some(command) = command {
                surface = surface.push(text::meta(command.display()));
            }
            surface = surface.push(
                container(scroll_area(container(log).padding(space::L).width(Fill)))
                    .height(220)
                    .width(Fill)
                    .class(Frame::Card(Surface::Sunk)),
            );
        }
        let mut page = Column::new().spacing(space::XL).push(text_column);
        if bar_or_output {
            page = page.push(
                container(surface)
                    .padding(space::L)
                    .width(Fill)
                    .class(Frame::Card(Surface::Panel)),
            );
        }
        page.max_width(760).into()
    }

    fn path_field(&self, folder: Folder) -> Element<'_, Message> {
        let (name, help, placeholder) = match folder {
            Folder::GameExe => (
                self.say("Game executable"),
                self.say(
                    "Your own copy of the title: game_scarlett_master.exe, outside the \
                     repository.",
                ),
                "path to game_scarlett_master.exe",
            ),
            Folder::DataDir => (
                self.say("Data folder"),
                self.say(
                    "Where the game writes its data; empty uses the launcher script's folder.",
                ),
                "<script folder>/data",
            ),
            Folder::CacheDir => (
                self.say("Shader cache"),
                self.say(
                    "The content-addressed shader cache; empty uses the launcher script's folder.",
                ),
                "<script folder>/cache",
            ),
        };
        let missing = folder == Folder::GameExe
            && !self.settings.game_exe.trim().is_empty()
            && !self.disk.game_exe;
        let field = text_field(placeholder, self.folder(folder))
            .on_input(move |value| Message::Folder(folder, value))
            .invalid(missing);
        let control = across![
            field,
            button(self.say("Browse…")).on_press(Message::Pick(folder))
        ]
        .spacing(space::M)
        .align_y(Center);
        let error = missing.then(|| self.say("There's no file there.").to_owned());
        form::field(name, control).help(help).error(error).into()
    }

    fn game_files_page(&self) -> Element<'_, Message> {
        let folders = group(self.say("Paths"))
            .description(self.say(
                "The executable and folders the launcher uses. Nothing is copied into the \
                 repository.",
            ))
            .item(
                form::form([
                    self.path_field(Folder::GameExe),
                    self.path_field(Folder::DataDir),
                    self.path_field(Folder::CacheDir),
                ])
                .padding([space::L, space::XL]),
            );
        // What the launcher starts from, and the way back to it: every page's own settings, not
        // the three paths above, which are the player's disk.
        let defaults = group(self.say("Defaults"))
            .description(self.say(
                "What this launcher ships with: Series S, Performance DLSS, 1440p, Hydra level \
                 of detail, no sharpening, no changed switches.",
            ))
            .row(
                row(self.say("Put the settings back"))
                    .description(self.say(
                        "Every page's settings go back to the defaults. The three paths above, \
                         the language and the light or dark pill stay as they are.",
                    ))
                    .control(
                        button(self.say("Restore defaults")).on_press(Message::Defaults),
                    ),
            );
        column![
            self.page_title(self.say("Game files")),
            folders,
            defaults
        ]
        .spacing(space::XL)
        .max_width(760)
        .into()
    }

    /// Which card Windows named, and the one row of [`crate::cards::PROFILES`] that fits it.
    ///
    /// Nothing here is a measurement, so the group says what the row is for and offers the one
    /// press that writes it into the settings above it; the console, upscaling, resolution, detail
    /// and sharpening the row carries stay visible and editable on this page afterwards.
    fn card_group(&self) -> Element<'_, Message> {
        let mut card = group(self.say("Your card")).description(self.say(
            "Windows names the adapter once, when the window opens, and the launcher looks for \
             the row that fits. No row here measures your frame rate: each is a starting point, \
             and what it writes stays editable above and below.",
        ));
        match self.card.as_deref() {
            Some(name) => {
                let (profile, at, matched) = crate::cards::suggestion(name);
                let chinese = self.settings.language == Language::Zh;
                let (label, wrote) = if chinese {
                    (profile.name_zh, profile.note_zh)
                } else {
                    (profile.name, profile.note)
                };
                let note = if matched {
                    wrote
                } else {
                    self.say(
                        "No row of this table matched the name; the catch-all row is the safe \
                         start rather than a guess.",
                    )
                };
                let said = format!("{} {}", self.say("Windows names it:"), name);
                card = card
                    .item(
                        container(text::meta(said))
                            .padding([space::L, space::XL])
                    )
                    .row(
                        row(label.to_owned())
                            .description(note)
                            .control(
                                button(self.say("Set up for this card"))
                                    .on_press(Message::Profile(at)),
                            ),
                    );
            }
            None => {
                card = card.item(
                    container(text::meta(self.say(
                        "This machine did not say which card it has, so the shipped defaults are \
                         what the page starts from.",
                    )))
                    .padding([space::L, space::XL]),
                );
            }
        }
        card.into()
    }

    fn performance_page(&self) -> Element<'_, Message> {
        let card = self.card_group();
        let console = group(self.say("Console"))
            .description(self.say("The console profile the title runs as."))
            .item(
                container(
                    choice(Some(self.settings.console))
                        .option(
                            Console::SeriesS,
                            "Series S",
                            self.say("720p internally; the lightest profile."),
                        )
                        .option(
                            Console::SeriesX,
                            "Series X",
                            self.say("Renders at the chosen resolution and upscales."),
                        )
                        .on_choose(Message::Console),
                )
                .padding([space::L, space::XL]),
            );
        let dlss = group(self.say("Upscaling"))
            .item(
                container(
                    choice(Some(self.settings.dlss))
                        .option(Dlss::Off, "Off", self.say("No upscaling."))
                        .option(
                            Dlss::Dlaa,
                            "DLAA",
                            self.say("Maximum quality, native resolution."),
                        )
                        .option(Dlss::Quality, "Quality", self.say("Sharper than balanced."))
                        .option(Dlss::Balanced, "Balanced", self.say("A middle ground."))
                        .option(
                            Dlss::Performance,
                            "Performance",
                            self.say("The fastest common mode."),
                        )
                        .option(
                            Dlss::UltraPerformance,
                            "Ultra performance",
                            self.say("Fastest, softest."),
                        )
                        .on_choose(Message::Dlss),
                )
                .padding([space::L, space::XL]),
            );
        let res = group(self.say("Resolution (Series X)"))
            .description(self.say("The render resolution before DLSS upscaling."))
            .item(
                container(
                    choice(Some(self.settings.res))
                        .option(Res::R1440, "1440p", self.say("Native 1440p scene."))
                        .option(
                            Res::R1080to1440,
                            "1080 → 1440p",
                            self.say("Render 1080p, upscale to 1440p."),
                        )
                        .option(Res::R4k, "4K", self.say("Native 4K scene; heavy."))
                        .on_choose(Message::Res),
                )
                .padding([space::L, space::XL]),
            );
        let detail = group(self.say("Level of detail"))
            .description(self.say(
                "How far the title draws fine models and small objects. See \
                 docs/highfps-8gb-profile.md.",
            ))
            .item(
                container(
                    choice(Some(self.settings.detail))
                        .option(Detail::Off, "Off", self.say("Use the title's own settings."))
                        .option(
                            Detail::Hydra,
                            "Hydra",
                            self.say("0.35 / 2.5 / 0.5: measured 21.7 fps."),
                        )
                        .option(
                            Detail::Low,
                            "Low",
                            self.say("0.25 / 3.5 / 1.5: fewer draws still."),
                        )
                        .option(
                            Detail::Custom,
                            "Custom",
                            self.say("Use the three numbers on Diagnostics."),
                        )
                        .on_choose(Message::Detail),
                )
                .padding([space::L, space::XL]),
            );
        let presets = crate::switches::PRESETS
            .iter()
            .enumerate()
            .fold(
                group(self.say("Switch presets"))
                    .description(self.say(
                        "Each one writes a whole set of switches, which stay visible and editable \
                         on the Switches page. They replace each other: applying a second preset \
                         overwrites the switches the two share.",
                    )),
                |group, (at, preset)| {
                    // The preset's name is an identifier and stays English; the sentence about it
                    // is only there in Chinese, which is where it was written.
                    let mut line = row(preset.name);
                    if self.settings.language == Language::Zh {
                        line = line.description(preset.zh);
                    }
                    group.row(line.control(
                        button(self.say("Apply")).on_press(Message::Preset(at)),
                    ))
                },
            );
        column![
            self.page_title(self.say("Performance")),
            card,
            console,
            dlss,
            res,
            detail,
            presets,
        ]
        .spacing(space::XL)
        .max_width(760)
        .into()
    }

    /// The switches the launcher script passes, each with what it does and what the script gives
    /// it. A value typed here is passed as the script's `-Set`; an empty one follows the script.
    fn switches_page(&self) -> Element<'_, Message> {
        let changed = self.settings.overrides.len();
        let find = group(self.say("Find a switch"))
            .description(self.say(
                "Part of a name or of an explanation. A value typed in a row is passed to the \
                 script's -Set and wins over the script's own line; emptying it puts the switch \
                 back on the script's value.",
            ))
            .item(
                container(
                    across![
                        text_field(self.say("VICTORY_TEXTURE_STAGE_MS, texture, memory"), &self.search)
                            .on_input(Message::SwitchSearch),
                        button(self.say("Show all"))
                            .on_press(Message::SwitchSearch(String::new())),
                        button(self.say("Reset")).on_press(Message::ResetOverrides),
                    ]
                    .spacing(space::M)
                    .align_y(Center),
                )
                .padding([space::L, space::XL]),
            );
        let state = group(self.say("What Play will pass"))
            .description(self.say(
                "Switches left alone keep following tools\\launch-all-inputs.ps1, so a new script \
                 default reaches you without editing anything here.",
            ))
            .item(
                container(text::interface(if changed == 0 {
                    self.say("Nothing changed: Play passes only what the script passes.")
                        .to_owned()
                } else {
                    let names = self
                        .settings
                        .overrides
                        .iter()
                        .map(|(name, value)| format!("{name}={value}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    crate::lang::fill(
                        self.settings.language,
                        "{} changed, passed as one -Set: {}",
                        &[&changed.to_string(), &names],
                    )
                }))
                .padding([space::L, space::XL]),
            );
        let shown = crate::switches::matching(&self.search);
        let mut cards: Vec<Element<'_, Message>> = vec![
            self.page_title(self.say("Switches")),
            find.into(),
            state.into(),
        ];
        for heading in &crate::switches::catalog().groups {
            let inside: Vec<&crate::switches::Switch> = shown
                .iter()
                .copied()
                .filter(|switch| switch.group == heading.id)
                .collect();
            if inside.is_empty() {
                continue;
            }
            // The group's name and the switch's sentence are the Chinese the catalogue was
            // written in; in English the group is its name and the note is the read site.
            // The catalogue is written in Chinese; the window shows the English name in EN and
            // the sentence explaining the group in either language.
            let count = crate::lang::fill(
                self.settings.language,
                "{} switches",
                &[&inside.len().to_string()],
            );
            let (title, note) = if self.settings.language == Language::Zh {
                (heading.title.clone(), format!("{} {count}", heading.zh))
            } else {
                (heading.en.clone(), count)
            };
            let mut card = group(title).description(note);
            for switch in inside {
                let name = switch.name.as_str();
                let current = self.settings.overrides.get(name).map_or("", String::as_str);
                let where_read = if switch.read.is_empty() {
                    self.say("the tree has no reader for it, so passing it changes nothing")
                        .to_owned()
                } else {
                    crate::lang::fill(self.settings.language, "read at {}", &[&switch.read])
                };
                // The catalogue's Chinese sentence ends in a full stop of its own; joining it to
                // the read site with the same mark twice would read as if the sentence broke off.
                let about = if self.settings.language == Language::Zh {
                    format!("{} · {where_read}", switch.zh.trim_end_matches('。'))
                } else {
                    where_read
                };
                card = card.row(
                    row(switch.name.clone())
                        .description(about)
                        .control(
                            text_field(
                                crate::lang::fill(self.settings.language, "script: {}", &[
                                    &switch.value,
                                ]),
                                current,
                            )
                            .on_input(move |value| Message::Override(name.to_owned(), value))
                            .width(170),
                        ),
                );
            }
            cards.push(card.into());
        }
        if cards.len() == 3 {
            cards.push(
                group(self.say("Nothing found"))
                    .description(crate::lang::fill(
                        self.settings.language,
                        "No switch's name or explanation holds “{}”.",
                        &[self.search.trim()],
                    ))
                    .into(),
            );
        }
        Column::with_children(cards)
            .spacing(space::XL)
            .max_width(760)
            .into()
    }

    fn diagnostics_page(&self) -> Element<'_, Message> {
        let custom = group(self.say("Custom level of detail"))
            .description(self.say("Used only when Performance → Level of detail is Custom."))
            .item(
                form::form([
                    form::field(
                        self.say("World LOD scale (0.05–1)"),
                        text_field("0.35", &self.settings.lod_scale)
                            .on_input(Message::LodScale)
                            .width(120),
                    )
                    .help("VICTORY_LOD_SCALE")
                    .into(),
                    form::field(
                        self.say("Small-object cull (0.25–16)"),
                        text_field("2.5", &self.settings.small_cull)
                            .on_input(Message::SmallCull)
                            .width(120),
                    )
                    .help("VICTORY_SMALL_CULL")
                    .into(),
                    form::field(
                        self.say("Vehicle LOD bias (-2–4)"),
                        text_field("0.5", &self.settings.vehicle_lod)
                            .on_input(Message::VehicleLod)
                            .width(120),
                    )
                    .help("VICTORY_VEHICLE_LOD_BIAS")
                    .into(),
                ])
                .padding([space::L, space::XL]),
            );
        let sharpen = group(self.say("Image quality"))
            .item(
                container(
                    choice(Some(self.settings.sharpen))
                        .option(Sharpen::Off, "Off", self.say("No additional sharpening."))
                        .option(
                            Sharpen::Q025,
                            "0.25",
                            self.say("Light NIS sharpening after DLSS."),
                        )
                        .option(Sharpen::Q050, "0.5", self.say("Medium."))
                        .option(Sharpen::Q075, "0.75", self.say("Strong."))
                        .option(Sharpen::Q100, "1", self.say("Strongest."))
                        .on_choose(Message::Sharpen),
                )
                .padding([space::L, space::XL]),
            );
        let imports = group(self.say("Missing imports"))
            .description(self.say(
                "What happens when the title calls a console function this runtime hasn't \
                 written. Passed to the script as -Unimplemented.",
            ))
            .item(
                container(
                    choice(Some(self.settings.unimplemented))
                        .option(
                            Unimplemented::Script,
                            "Script",
                            self.say(
                                "Leave it to tools\\launch-all-inputs.ps1, whose own choice is trap.",
                            ),
                        )
                        .option(
                            Unimplemented::Trap,
                            "trap",
                            self.say(
                                "Stop at the call, so a missing import shows up with a stack \
                                 rather than a silent zero.",
                            ),
                        )
                        .option(
                            Unimplemented::Zero,
                            "zero",
                            self.say(
                                "Log it once and carry on, where the title survives the zero.",
                            ),
                        )
                        .on_choose(Message::Unimplemented),
                )
                .padding([space::L, space::XL]),
            );
        let switches = group(self.say("Switches"))
            .row(
                row(self.say("Coexist input"))
                    .description(self.say(
                        "Keyboard/mouse and gamepad together; off is the title's native input.",
                    ))
                    .control(
                        switch(self.settings.input == InputMode::Coexist)
                            .on_toggle(|on| Message::Input(if on { InputMode::Coexist } else { InputMode::Native })),
                    ),
            )
            .row(
                row(self.say("Every optimisation"))
                    .description(self.say(
                        "Turn on the measured low-level switches (-Every); for experiments.",
                    ))
                    .control(switch(self.settings.every).on_toggle(Message::Every)),
            )
            .row(
                row(self.say("Log gamepad input"))
                    .description(self.say("Write gamepad events to the log (-GamepadLog)."))
                    .control(switch(self.settings.gamepad_log).on_toggle(Message::GamepadLog)),
            );
        column![
            self.page_title(self.say("Diagnostics")),
            custom,
            sharpen,
            imports,
            switches,
        ]
        .spacing(space::XL)
        .max_width(760)
        .into()
    }

    fn build_page(&self) -> Element<'_, Message> {
        let info = group(self.say("Building from source"))
            .description(self.say(
                "Builds the native runtime from source; then Play starts the game with the chosen \
                 settings.",
            ))
            .item(
                container(
                    text::interface(self.say(
                        "Build runs `cargo build --release --locked -p victory` in the repository. \
                         The built executable is target\\release\\victory.exe. You only need to \
                         build once, after updating the sources.",
                    )),
                )
                .padding([space::L, space::XL]),
            );
        let status = group(self.say("Status"))
            .row(
                row(self.say("Runtime built"))
                    .description(self.say("target\\release\\victory.exe exists."))
                    .control(text::meta(self.say(if self.disk.victory {
                        "Yes"
                    } else {
                        "Not yet"
                    }))),
            );
        // The game translates each shader the first time it meets it, while it draws. Doing that
        // offline fills the cache Play reads, so the first walk into the world has less to compile.
        let busy = self.running.is_some();
        let precompile = button(self.say("Precompile shaders"))
            .on_press_maybe((!busy).then_some(Message::Act(Action::Run(Kind::Precompile))));
        let shaders = group(self.say("Shaders"))
            .description(self.say(
                "Translates every shader the game ships into the cache before the first run, \
                 on every core. It starts nothing of the game and writes nothing into the \
                 repository; the cache is the folder Play reads. It takes a while and uses the \
                 GPU, because each shader also gets its host pipeline.",
            ))
            .item(container(precompile).padding([space::L, space::XL]))
            .row(
                row(self.say("Check every shader"))
                    .description(self.say(
                        "Passes --validate, so dxil.dll's validator reads every shader that comes \
                         out of the translation. Slower, and the thing to turn on before \
                         reporting a shader fault.",
                    ))
                    .control(
                        switch(self.settings.validate_shaders)
                            .on_toggle(Message::ValidateShaders),
                    ),
            )
            .row(
                row(self.say("Worker threads"))
                    .description(self.say("Passes --jobs; empty uses every logical core."))
                    .control(
                        text_field("all cores", &self.settings.translate_jobs)
                            .on_input(Message::TranslateJobs)
                            .width(110),
                    ),
            )
            .item(
                container(
                    text::interface(self.say(
                        "Once you have played, the log names each shader by a 16-digit hash. \
                         `victory translate --warm <that list>` translates only those, after \
                         setting VICTORY_HOST_WAVE and VICTORY_VIEW_LIMIT to what the log says \
                         of the host.",
                    )),
                )
                .padding([space::L, space::XL]),
            );
        column![
            self.page_title(self.say("Build")),
            info,
            status,
            shaders
        ]
        .spacing(space::XL)
        .max_width(760)
        .into()
    }

    pub fn style(&self, theme: &Theme) -> iced::theme::Style {
        self.chrome.style(theme)
    }

    pub fn resize(&mut self, size: Size) {
        self.chrome.resize(size);
    }

    pub fn mode(&self) -> Mode {
        match self.settings.shade {
            Shade::Dark => Mode::Dark,
            Shade::Light => Mode::Light,
        }
    }
}

fn wait(delay: Duration) -> Task<Message> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let _ = sender.send(Instant::now());
    });
    Task::perform(receiver, |at| {
        Message::SceneTick(at.unwrap_or_else(|_| Instant::now()))
    })
}
