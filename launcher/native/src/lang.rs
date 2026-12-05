// SPDX-License-Identifier: GPL-3.0-or-later

//! The window in two languages: the English it is written in, and a Chinese table keyed by that
//! English itself. Keying on the English means a string with no entry shows in English instead of
//! showing nothing, and a new string cannot silently disappear from the Chinese build — it just
//! stays English until its row is added. `settings.language` picks between them, the pill in the
//! header bar switches it, and it is saved with everything else.
//!
//! What stays English on purpose: paths and file names, `VICTORY_*` names, `cargo` and script
//! command lines, the version line, and anything quoting the game or the runtime. Translating
//! those would make them harder to match against a log, not easier to read.

use crate::config::Language;

/// Every Chinese string, keyed by the English it replaces. One row per string the window shows;
/// `tests` below keeps the table honest about duplicates and about the words the tests press.
const ZH: &[(&str, &str)] = &[
    // The pages and the header.
    ("Play", "开始"),
    ("Game files", "游戏文件"),
    ("Performance", "性能"),
    ("Switches", "开关"),
    ("Diagnostics", "诊断"),
    ("Build", "构建"),
    ("Dark", "深色"),
    ("Light", "浅色"),
    ("Output", "输出"),
    // Paths.
    ("Game executable", "游戏程序"),
    (
        "Your own copy of the title: game_scarlett_master.exe, outside the repository.",
        "你自己那份游戏程序（game_scarlett_master.exe），必须放在仓库外面。",
    ),
    ("path to game_scarlett_master.exe", "指向 game_scarlett_master.exe 的路径"),
    ("Data folder", "数据目录"),
    (
        "Where the game writes its data; empty uses the launcher script's folder.",
        "游戏写数据的目录；留空就用启动脚本所在的目录。",
    ),
    ("Shader cache", "着色器缓存"),
    (
        "The content-addressed shader cache; empty uses the launcher script's folder.",
        "按内容寻址的着色器缓存；留空就用启动脚本所在的目录。",
    ),
    ("Browse…", "浏览…"),
    ("There's no file there.", "这个位置上没有文件。"),
    ("Paths", "路径"),
    (
        "The executable and folders the launcher uses. Nothing is copied into the repository.",
        "启动器用的程序与目录。不会往仓库里拷任何东西。",
    ),
    (
        "Settings", 
        "设置",
    ),
    (
        "Restore defaults",
        "恢复默认",
    ),
    (
        "Puts every setting back to what the launcher ships with — console, DLSS, resolution, \
         level of detail, sharpening, input, language and the changed switches — and leaves the \
         three paths alone, because those are yours.",
        "把每项设置都恢复成启动器出厂的样子——主机、DLSS、分辨率、细节层次、锐化、输入、\
         语言，以及改过的开关——三个路径不动，因为那是你的。",
    ),
    // The console, the upscaler and the resolution.
    ("Console", "主机型号"),
    ("The console profile the title runs as.", "游戏按哪台主机跑。"),
    ("Series S", "Series S"),
    ("720p internally; the lightest profile.", "内部 720p；最轻的档。"),
    ("Series X", "Series X"),
    ("Renders at the chosen resolution and upscales.", "按所选分辨率渲染再放大。"),
    ("Upscaling", "放大方式"),
    ("Off", "关"),
    ("No upscaling.", "不放大。"),
    ("DLAA", "DLAA"),
    ("Maximum quality, native resolution.", "最高画质，原生分辨率。"),
    ("Quality", "质量"),
    ("Sharper than balanced.", "比均衡更锐。"),
    ("Balanced", "均衡"),
    ("A middle ground.", "折中。"),
    ("The fastest common mode.", "最常用的快档。"),
    ("Ultra performance", "极致性能"),
    ("Fastest, softest.", "最快，也最糊。"),
    ("Resolution (Series X)", "分辨率（Series X）"),
    (
        "The render resolution before DLSS upscaling.",
        "DLSS 放大之前的渲染分辨率。",
    ),
    ("1440p", "1440p"),
    ("Native 1440p scene.", "原生 1440p 场景。"),
    ("1080 → 1440p", "1080 → 1440p"),
    ("Render 1080p, upscale to 1440p.", "渲染 1080p，放大到 1440p。"),
    ("2160p", "2160p"),
    ("Native 4K scene; heavy.", "原生 4K 场景；很重。"),
    // Level of detail.
    ("Level of detail", "细节层次"),
    (
        "How far the title draws fine models and small objects. See docs/highfps-8gb-profile.md.",
        "游戏把精细模型和小物件画到多远。见 docs/highfps-8gb-profile.md。",
    ),
    ("Use the title's own settings.", "用游戏自己那一套。"),
    ("Hydra", "Hydra"),
    ("0.35 / 2.5 / 0.5: measured 21.7 fps.", "0.35 / 2.5 / 0.5：实测 21.7 fps。"),
    ("Low", "低"),
    ("0.25 / 3.5 / 1.5: fewer draws still.", "0.25 / 3.5 / 1.5：draw 更少。"),
    ("Custom", "自定义"),
    ("Use the three numbers on Diagnostics.", "用诊断页上那三个数。"),
    // Switches.
    ("Switch presets", "开关预设"),
    ("Apply", "应用"),
    ("Find a switch", "找开关"),
    ("Show all", "全部显示"),
    ("Reset", "复位"),
    ("VICTORY_TEXTURE_STAGE_MS, texture, memory", "VICTORY_TEXTURE_STAGE_MS、纹理、内存"),
    ("What Play will pass", "「开始」会传什么"),
    (
        "Nothing changed: Play passes only what the script passes.",
        "没有改动：只传脚本本来就会传的。",
    ),
    (
        "the tree has no reader for it, so passing it changes nothing",
        "代码里没人读它，传了也不会有变化",
    ),
    ("read at {}", "读取位置 {}"),
    ("script: {}", "脚本值 {}"),
    ("changed", "已改"),
    ("Nothing found", "没找到"),
    ("No switch's name or explanation holds “{}”.", "没有开关的名字或说明含“{}”。"),
    (
        "A switch's value as the launcher script sets it. Type a value to pass your own; empty \
         passes the script's.",
        "开关按启动脚本设的值。输入一个值就传你自己的；留空就传脚本的。",
    ),
    // Custom detail and picture.
    ("Custom level of detail", "自定义细节层次"),
    (
        "Used only when Performance → Level of detail is Custom.",
        "只在「性能 → 细节层次」选自定义时生效。",
    ),
    ("World LOD scale (0.05–1)", "世界细节缩放（0.05–1）"),
    ("Small-object cull (0.25–16)", "小物件剔除（0.25–16）"),
    ("Vehicle LOD bias (-2–4)", "载具细节偏移（-2–4）"),
    ("Image quality", "画面"),
    ("No additional sharpening.", "不加锐化。"),
    ("0.25", "0.25"),
    ("Light NIS sharpening after DLSS.", "DLSS 之后轻度 NIS 锐化。"),
    ("Medium.", "中等。"),
    ("Strong.", "强。"),
    ("Strongest.", "最强。"),
    ("Coexist input", "输入共存"),
    (
        "Keyboard/mouse and gamepad together; off is the title's native input.",
        "键鼠和手柄同时可用；关掉就是游戏原生的输入方式。",
    ),
    ("Every optimisation", "全开优化"),
    (
        "Turn on the measured low-level switches (-Every); for experiments.",
        "打开那批实测过的底层开关（-Every）；用来做实验。",
    ),
    ("Log gamepad input", "记录手柄输入"),
    (
        "Write gamepad events to the log (-GamepadLog).",
        "把手柄事件写进日志（-GamepadLog）。",
    ),
    // Build.
    ("Building from source", "从源码构建"),
    (
        "Builds the native runtime from source; then Play starts the game with the chosen settings.",
        "从源码构建原生运行时；之后点「开始」用选好的设置启动游戏。",
    ),
    ("Status", "状态"),
    ("Runtime built", "运行时已构建"),
    ("target\\release\\victory.exe exists.", "target\\release\\victory.exe 存在。"),
    ("Yes", "是"),
    ("Not yet", "还没有"),
    ("Shaders", "着色器"),
    ("Precompile shaders", "预编译着色器"),
    (
        "Translates every shader the game ships into the cache before the first run, on every \
         core. It starts nothing of the game and writes nothing into the repository; the cache \
         is the folder Play reads. It takes a while and uses the GPU, because each shader also \
         gets its host pipeline.",
        "在第一次运行之前，把游戏里的每个着色器都翻译进缓存，用满所有核心。它不会启动游戏的\
         任何东西，也不会往仓库里写；缓存就是「开始」读的那个目录。要花一些时间，并且会用\
         显卡，因为每个着色器还会建一条宿主管线。",
    ),
    // What the commands are called, and how they end.
    ("Cancel", "取消"),
    ("Stop", "停止"),
    ("Precompile", "预编译"),
    ("Building the runtime", "正在构建运行时"),
    ("Starting the game", "正在启动游戏"),
    ("Precompiling the game's shaders", "正在预编译游戏着色器"),
    (
        "Choose your game's executable on the Game files page to begin.",
        "先在「游戏文件」页选好游戏程序才能开始。",
    ),
    ("There's no executable there: {}", "这个位置上没有可执行文件：{}"),
    (
        "Choose your game's executable on the Game files page.",
        "在「游戏文件」页选好游戏程序。",
    ),
    ("Running", "运行中"),
    ("Stopped", "已停止"),
    ("Failed", "失败"),
    ("Setup", "待设置"),
    ("Ready", "就绪"),
    ("Build first", "先构建"),
    ("The launcher script", "启动脚本"),
    ("{} was cancelled.", "{} 已取消。"),
    ("The runtime isn't built yet. Build it, then play.", "运行时还没构建。先构建，再开始。"),
    ("Ready to play {}", "可以开始了：{}"),
    (
        "Precompile the game's shaders before the first run.",
        "第一次跑之前先预编译游戏的着色器。",
    ),
    ("exit code {}", "退出码 {}"),
    ("it didn't run", "它没跑起来"),
    ("Defaults", "默认值"),
    ("What this launcher ships with: Series S, Performance DLSS, 1440p, Hydra level of detail, no sharpening, no changed switches.", "出厂设置：Series S、Performance DLSS、1440p、Hydra 细节、不锐化、不改开关。"),
    ("Put the settings back", "恢复出厂设置"),
    ("Every page's settings go back to the defaults. The three paths above, the language and the light or dark pill stay as they are.", "每一页的设置都回到出厂值。上面三条路径、语言和深浅色不动。"),
    ("Each one writes a whole set of switches, which stay visible and editable on the Switches page. They replace each other: applying a second preset overwrites the switches the two share.", "每个预设写一整套开关，写进去以后照样在「开关」页里看得见、改得动。预设之间互相覆盖：套第二个会把两边共用的开关改写。"),
    ("Part of a name or of an explanation. A value typed in a row is passed to the script's -Set and wins over the script's own line; emptying it puts the switch back on the script's value.", "名字或说明里的一段都行。行里填的值会通过脚本的 -Set 传进去，盖过脚本自己那行；清空就退回脚本的值。"),
    ("Switches left alone keep following tools\\launch-all-inputs.ps1, so a new script default reaches you without editing anything here.", "没动过的开关继续跟 tools\\launch-all-inputs.ps1 走，脚本改了默认值，你这边不用改任何东西就能跟上。"),
    ("Build runs `cargo build --release --locked -p victory` in the repository. The built executable is target\\release\\victory.exe. You only need to build once, after updating the sources.", "构建就是在仓库里跑 `cargo build --release --locked -p victory`，出来的程序是 target\\release\\victory.exe。源码更新以后构建一次就够。"),
    ("Once you have played, the log names each shader by a 16-digit hash. `victory translate --warm <that list>` translates only those, after setting VICTORY_HOST_WAVE and VICTORY_VIEW_LIMIT to what the log says of the host.", "玩过一次以后，日志里每个着色器都有一个 16 位哈希。先按日志里宿主的那两个值设好 VICTORY_HOST_WAVE 和 VICTORY_VIEW_LIMIT，再用 `victory translate --warm <那份清单>` 只翻这些。"),
    ("{} switches", "{} 个开关"),
    ("Launcher {}", "启动器 {}"),
    ("{} · {} DLSS · {} detail", "{} · {} DLSS · 细节：{}"),
    // What the launcher says about a bug report, the precompile's own options, a missing
    // import, and a machine that cannot run the title at all.
    ("Copy info for a bug report", "复制问题报告信息"),
    ("Copied. Paste it wherever you're reporting the problem.", "已复制。贴到你要报问题的地方就行。"),
    ("The settings, the paths and the last lines of output, with your folder named %USERPROFILE% and the game's own hashes taken out.", "设置、路径和最后几行输出；里面的用户目录写成 %USERPROFILE%，游戏自己的哈希都去掉。"),
    ("Missing imports", "缺失的导入"),
    ("What happens when the title calls a console function this runtime hasn't written. Passed to the script as -Unimplemented.", "游戏调到本运行时还没写的控制台函数时怎么办。通过 -Unimplemented 传给脚本。"),
    ("Leave it to tools\\launch-all-inputs.ps1, whose own choice is trap.", "交给 tools\\launch-all-inputs.ps1，脚本自己的选择是 trap。"),
    ("Stop at the call, so a missing import shows up with a stack rather than a silent zero.", "在调用处停下，缺的导入会带着调用栈出现，而不是悄悄返回 0。"),
    ("Log it once and carry on, where the title survives the zero.", "记一次日志然后继续，用于游戏扛得住这个 0 的情况。"),
    ("Check every shader", "校验每个着色器"),
    ("Passes --validate, so dxil.dll's validator reads every shader that comes out of the translation. Slower, and the thing to turn on before reporting a shader fault.", "传 --validate，让 dxil.dll 的校验器把翻译出来的每个着色器读一遍。慢一些，报着色器问题之前该打开它。"),
    ("Worker threads", "工作线程"),
    ("Passes --jobs; empty uses every logical core.", "传 --jobs；留空就用满所有逻辑核心。"),
    ("{} changed, passed as one -Set: {}", "改了 {} 个，作为一条 -Set 传下去：{}"),
    ("This processor has no AVX2, which the runtime needs to start the title. There is nothing to try here: the game can't run on this machine.", "这颗处理器没有 AVX2，而运行时需要它才能启动游戏。这里没有别的办法可试：这台机器跑不了这个游戏。"),
    ("{}: {}", "{}：{}"),
    ("{} failed", "{} 失败"),
    // What the Performance page says about the card it found, and the one press that writes
    // a row of cards.rs into the settings.
    ("Your card", "你的显卡"),
    ("Windows names the adapter once, when the window opens, and the launcher looks for the row that fits. No row here measures your frame rate: each is a starting point, and what it writes stays editable above and below.", "窗口打开时，Windows 会报一次显卡型号，启动器再找对得上的那一行。这里的每一行都不是实测帧数，只是个起点；它写进去的设置随时能在上下两栏里改。"),
    ("Windows names it:", "Windows 报的型号："),
    ("Set up for this card", "按这张卡设置"),
    ("Set up for {}.", "已按 {} 设置。"),
    ("No row of this table matched the name; the catch-all row is the safe start rather than a guess.", "表里没有一行对得上这个名字；兜底那行是安全的起点，不是猜的。"),
    ("This machine did not say which card it has, so the shipped defaults are what the page starts from.", "这台机器没报出显卡型号，所以这一页从出厂默认值开始。"),
];

/// The English string, or its Chinese row.
pub fn t(language: Language, english: &'static str) -> &'static str {
    match language {
        Language::En => english,
        Language::Zh => ZH
            .iter()
            .find_map(|(key, chinese)| (*key == english).then_some(*chinese))
            .unwrap_or(english),
    }
}

/// The translated template with its `{}` filled in order: `fill(language, "read at {}", &[site])`.
/// A template with more holes than parts keeps the extra holes, so a mistake shows itself in the
/// window instead of panicking on a background thread.
pub fn fill(language: Language, english: &'static str, parts: &[&str]) -> String {
    let template = t(language, english);
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    let mut parts = parts.iter();
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        match parts.next() {
            Some(part) => out.push_str(part),
            None => out.push_str("{}"),
        }
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// Every row, for the tests and for anything that wants to know whether a language is complete.
pub fn rows() -> &'static [(&'static str, &'static str)] {
    ZH
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Page;

    #[test]
    fn every_page_has_a_chinese_title() {
        for page in Page::ALL {
            let english = page.title();
            let chinese = t(Language::Zh, english);
            assert_ne!(chinese, english, "{english} has no Chinese title");
        }
    }

    #[test]
    fn english_is_the_string_it_was_given() {
        for page in Page::ALL {
            assert_eq!(t(Language::En, page.title()), page.title());
        }
        assert_eq!(t(Language::En, "a string nobody translated"), "a string nobody translated");
    }

    #[test]
    fn a_string_without_a_row_stays_english() {
        assert_eq!(t(Language::Zh, "VICTORY_TEXTURE_STAGE_MS"), "VICTORY_TEXTURE_STAGE_MS");
        assert_eq!(t(Language::Zh, "no such row"), "no such row");
    }

    #[test]
    fn no_row_is_listed_twice_and_none_is_empty() {
        let mut keys: Vec<&str> = rows().iter().map(|(key, _)| *key).collect();
        let before = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), before, "a key is listed twice");
        for (key, chinese) in rows() {
            assert!(!key.trim().is_empty(), "an empty key");
            assert!(!chinese.trim().is_empty(), "{key} has no Chinese");
        }
    }

    #[test]
    fn holes_are_filled_in_order() {
        assert_eq!(
            fill(Language::En, "read at {}", &["draw.rs:202"]),
            "read at draw.rs:202"
        );
        assert_eq!(
            fill(Language::Zh, "read at {}", &["draw.rs:202"]),
            "读取位置 draw.rs:202"
        );
        assert_eq!(
            fill(Language::Zh, "There's no executable there: {}", &["D:\\x.exe"]),
            "这个位置上没有可执行文件：D:\\x.exe"
        );
        assert_eq!(fill(Language::En, "no holes", &["ignored"]), "no holes");
        // A missing part shows the hole rather than panicking.
        assert_eq!(fill(Language::En, "a {} and a {}", &["b"]), "a b and a {}");
    }

    #[test]
    fn the_words_the_window_presses_are_translated() {
        for word in [
            "Play",
            "Build",
            "Precompile",
            "Cancel",
            "Browse…",
            "Apply",
            "Reset",
            "Show all",
            "Restore defaults",
        ] {
            assert_ne!(t(Language::Zh, word), word, "{word} has no Chinese");
        }
    }
}
