# leowenya 换 larp 底座 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** 把 `_port` 树换成 DelusionFix larp-src 底座并改名为 leowenya，移植 save_share，门禁绿 + 游戏菜单可见。

**Architecture:** 先验证底座能跑（构建 + 实测菜单），再在 main 上删 victory 树、拷入底座、全树改名、叠 save_share 与 policy；每步独立提交，tag 留回滚点。

**Tech Stack:** Rust 1.98.1（`rust-toolchain.toml`），Cargo workspace，PowerShell（Windows），目标三元组 `x86_64-pc-windows-msvc`。

**Spec:** `docs/superpowers/specs/2026-12-07-larp-base-design.md`（设计已批准；实现读两份）

## Global Constraints

- 游戏本体字节永不进仓库：xtask policy 全绿是每步的门。
- 来源快照：`G:\Leonida\_tmp\DelusionFix`（v1.5.1）之 `larp-src/`；拷前实测菜单正常并把 hash 记入 README origin 注释；跑不起来则回退纯 larp HEAD（`G:\Leonida\_repos\larp`）。
- 改名铁律：`larp-`→`leowenya-`（crate/目录），`larp_`→`leowenya_`（代码路径），`LARP_`→`LEOWENYA_`（环境变量），binary `leowenya.exe`，数据目录 `%LOCALAPPDATA%\leowenya`，`.larp-root`→`.leowenya-root`（含 `policy.rs` 常量同步）。
- 验收 `grep -ri larp` 全树（除 `.git/target/worktrees/历史文档`）只剩一处 origin 注释。
- 不动 `G:\Leonida\_repos\larp`；不动用户 `%LOCALAPPDATA%\larp` 数据；不建 upstream remote；不写自动迁移代码。
- 每 task 一或多 commit 也行，但替换/改名/移植三类变更永不混在一个 commit 里。

## Review Focus

- 存档导入误删 SettingsProfileSettings：`apply` 必须保留已有 settings，移植时带测试钉住现有语义。
- 用户沿用旧 `LARP_*`/旧 bat：新 binary 忽略未知旧变量且文档写明，否则"配置不生效"查无可查。
- 冷缓存首次启动慢：验证标准区分冷/暖，20 秒预算只卡暖缓存。
- 改名漏运行时字符串：窗口标题、log target、panic 文案里的 larp 会进截图和日志，grep 必须覆盖 `.rs` 全文而不仅标识符。
- 验证前忘拷 data（含 SettingsProfileSettings）：title 会退回 19 draws 误判为回归；验证步骤强制先拷。

---

### Task 1：底座预验证（DelusionFix larp-src 能跑出菜单）

**Files:**
- Modify: 无（只在 `G:\Leonida\_tmp\DelusionFix\larp-src` 内构建，不改 `_port`）
- Test: 人工看游戏窗口（用户确认菜单可见）

**Interfaces:**
- Consumes: 无
- Produces: `BASE_HASH`（`git -C G:\Leonida\_tmp\DelusionFix rev-parse --short HEAD`，预期 `d788ce2`）、`BASE_OK=true/false`（Task 3 的来源开关）

- [x] **Step 1：构建 release**：`cargo build --release -p larp`（workdir `G:\Leonida\_tmp\DelusionFix\larp-src`）。Expected：EXIT 0，产物 `target\release\larp.exe`。
- [x] **Step 2：备齐运行时**：确认 `D3D12\`（Agility）、SDL3、`shader-replace\` 在 exe 旁（缺则从 `G:\Leonida\_repos\larp\target\release\` 复制，不回写）。
- [x] **Step 3：启动验证**：`.\target\release\larp.exe run "G:\Leonida\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe" --execute --console series-s`，后台跑，看窗口标题 `8 draws/frame` 且请用户确认菜单可见。Expected：菜单可见。
- [x] **Step 4：记录结论**：`BASE_OK=true` 则记下 hash；`false` 则来源切换为 `G:\Leonida\_repos\larp` HEAD 并重做 Step 1–3（最多一轮）。
- [x] **Step 5：关游戏清场**：`taskkill /F /IM larp.exe`，确认进程退出。

### Task 2：Git 回滚点

**Files:**
- Modify: 无（仅 git 操作）

**Interfaces:**
- Consumes: 无
- Produces: tag `victory-base-final` = `a2724ed4`（Task 3 的回滚锚点）

- [x] **Step 1：确认起点干净**：`git -C G:\Leonida\_port status --porcelain`。Expected：仅 `?? docs/superpowers/`（设计 + 本计划两份文档）。
- [x] **Step 2：打 tag**：`git -C G:\Leonida\_port tag victory-base-final a2724ed4`。Expected：`git rev-parse victory-base-final` 输出 `a2724ed4…`。
- [x] **Step 3：先提交设计与计划**：`git add docs/superpowers && git commit -m "docs: larp-base swap design and plan"`。Expected：`status --porcelain` 为空。

### Task 3：树替换（删 victory，拷入底座，原样落库）

**Files:**
- Delete: `_port` 下除 `.git/`、`docs/superpowers/`、`target/`（如有）外的一切 git 跟踪文件
- Create: 底座全树（`larp-src/` 内容，不含其 `target/`；`_port/target/` 如存在则删）
- Test: 文件级 diff（底座来源 vs `_port`，除 `.git/docs/superpowers` 外零差异）

**Interfaces:**
- Consumes：Task 1 的 `BASE_HASH` + 来源路径
- Produces：`_port` = 纯底座树（未改名），commit `chore: replace victory tree with <base> base (<hash>)`

- [x] **Step 1：删 victory 跟踪文件**：`git -C G:\Leonida\_port rm -r --cached .` 后删除工作区文件，仅保留 `.git/` 与 `docs/superpowers/`（`target/` 整目录删）。Expected：`git status --porcelain` 全是 `D` + 保留项。
- [x] **Step 2：拷入底座**：robocopy 来源 → `_port`，排除 `target/`、`.git/`。Expected：`_port\apps\larp\src\main.rs`、`_port\crates\larp-gpu`、`_port\.larp-root`、`_port\Cargo.toml` 存在。
- [x] **Step 3：验纯度**：`git diff --no-index --stat <来源> <_port>` 过滤 `target/.git/docs/superpowers` 后为空。Expected：零差异。
- [x] **Step 4：提交**：`git add -A && git commit -m "chore: replace victory tree with <base> base (<hash>)"`（`<base>`=delusionfix-larp-src 或 larp，写实际用的）。Expected：`status` 干净。

### Task 4：全树改名 leowenya

**Files:**
- Modify：约 297 个含 `larp|LARP` 命中的文件 + 目录改名（`crates/larp-*`→`crates/leowenya-*`，`apps/larp`→`apps/leowenya`）+ `Cargo.toml` 包名 + `Cargo.lock` 重生成 + `.larp-root`→`.leowenya-root`
- Test：`grep -ri larp`（除 `.git/target/worktrees/历史文档`）只剩 origin 注释；`cargo build --release -p leowenya` 通过

**Interfaces:**
- Consumes：Task 3 的纯底座树
- Produces：全 leowenya 身份树，binary 名 `leowenya.exe`，env 前缀 `LEOWENYA_`，commit `chore: rename larp base to leowenya`

- [x] **Step 1：写改名脚本**（一次性，跑完即删，不进仓库）：顺序替换 `larp-`→`leowenya-`、`larp_`→`leowenya_`、`LARP_`→`LEOWENYA_`、大小写变体（`Larp`→`Leowenya` 先查有无）、`larp.exe`→`leowenya.exe`、`larp.toml`（若有）、文案 `larp`→`leowenya`；目录改名；`.larp-root` 改名。Expected：脚本可重复跑且幂等（跑两遍第二遍零改动）。
- [x] **Step 2：跑脚本并修 Cargo**：跑脚本；`Cargo.toml` workspace members 与 `[package] name` 核对；删 `Cargo.lock` 后 `cargo generate-lockfile --offline` 不行则正常联网生成。Expected：`cargo metadata --no-deps --format-version 1` 列出 `leowenya` 包。
- [x] **Step 3：加 origin 注释**：README 顶部加底座来源（base 名 + hash + 日期），这是 `grep -ri larp` 唯一的合法残留。Expected：注释含 hash。
- [x] **Step 4：验零残留**：`grep -ri larp`（范围：全树除 `.git/target/worktrees` 与 git 历史）。Expected：仅 origin 注释命中。
- [x] **Step 5：验构建**：`cargo build --release -p leowenya`。Expected：EXIT 0，`target\release\leowenya.exe` 存在。
- [x] **Step 6：提交**：`git add -A && git commit -m "chore: rename larp base to leowenya"`。Expected：`status` 干净。

### Task 5：门禁与政策（CI + xtask policy + AGENTS.md）

**Files:**
- Create：`.github/workflows/ci.yml`（按 larp 上游 CI 改写：hygiene + `cargo test --workspace` + blob scoping 单测 + `cargo check --workspace --features diagnostics` + `cargo build --release -p leowenya`，包名/路径改名）
- Create：`xtask/`（从 tag `victory-base-final` 取 victory 版 policy 源码，包改名，`VICTORY_*` 引用改为 `LEOWENYA_*`，`.leowenya-root` 常量同步）
- Modify：`AGENTS.md`、`CLAUDE.md`（按新树重写：删 victory 行号/开关数，保留 asset policy 硬约束 + issues/PR 流程）
- Test：`cargo xtask policy` 全绿；CI 命令逐条本地跑通

**Interfaces:**
- Consumes：Task 4 的改名树；`git show victory-base-final:xtask/src/policy.rs` 等 victory policy 源码
- Produces：门禁定义（commit `chore: gates and policy for leowenya base`）

- [x] **Step 1：取 victory policy 源码**：`git show victory-base-final:xtask/...` 逐文件取出（`Cargo.toml`、`src/main.rs`、`src/policy.rs`、hooks 相关）。Expected：文件清单与 victory 一致。
- [x] **Step 2：改名并落库**：包名/路径/`VICTORY_*`→`LEOWENYA_*`/root marker 同步；workspace members 加 `xtask`。Expected：`cargo xtask policy` 可运行。
- [x] **Step 3：policy 全绿**：`cargo xtask policy`。Expected：全部 ok（数量如实记录）。
- [x] **Step 4：写 CI**：按 larp 上游 `.github/workflows/ci.yml` 改写（hygiene 段原样保留：LF 脚本、locales JSON、PR 二进制拦截；windows 段四条命令包名改 `leowenya`）。Expected：文件就位。
- [x] **Step 5：本地跑 CI 四条**：`cargo test --workspace`、`cargo test -p leowenya-gpu --lib legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`、`cargo check --workspace --features diagnostics`、`cargo build --release -p leowenya`。Expected：全 EXIT 0（失败则修代码不修门，修完重跑）。
- [x] **Step 6：重写 AGENTS.md/CLAUDE.md**：按新树实况写（crate 名、命令、门禁定义），保留 asset policy 与 issues/PR 章节。Expected：文档与实际命令一致。
- [x] **Step 7：提交**：`git add -A && git commit -m "chore: gates and policy for leowenya base"`。Expected：`status` 干净。

### Task 6：移植 save_share

**Files:**
- Create：`crates/leowenya-gpu/src/save_share.rs`（源自 `git show victory-base-final:crates/victory-gpu/src/save_share.rs`，`VICTORY_SAVE_DATA/SHARE`→`LEOWENYA_*`，USER/SCID 常量保留）
- Modify：`crates/leowenya-gpu/src/lib.rs`（加 `pub mod save_share;`）、`crates/leowenya-hle/src/lib.rs`（加 re-export）、`crates/leowenya-hle/src/modules/xgamesave.rs`（加 `apply_staged_import` wrapper 调 `leowenya_gpu::save_share::start`）、`apps/leowenya/src/run.rs`（title 打印后调用 wrapper 并打印返回行）、菜单入口（见 Step 1 结论）
- Test：既有 `save_share` 单测随文件来；新增一测钉 `apply` 保留已有 settings；游戏内导入导出各一次（Task 7）

**Interfaces:**
- Consumes：Task 4/5 的树；victory 版 `save_share.rs:1-60` 行为头注释（语义权威）
- Produces：`leowenya_hle::save_share::{data,share,stamp,export,exports,stage,staged,apply,start}` + `xgamesave::apply_staged_import(&Path,&Path)->Option<String>`，commit `feat: port save_share (save import/export)`

- [x] **Step 1：survey 菜单落点**：读 `crates/leowenya-hle/src/settings/menu.rs` 与 `crates/leowenya-game/src/settings.rs`（`Kind/Target/Setting`），结论二选一：菜单支持动作行则加 EXPORT/IMPORT SAVE 两行；不支持则加 CLI 子命令（`leowenya saves export|import`）+ run.rs 自举不变。Expected：结论写进 commit message。
- [x] **Step 2：落模块并接线**：拷文件、改 env 名、加四个接线点（gpu lib.rs、hle lib.rs、xgamesave wrapper、run.rs 调用）。`zlib-rs` 已是 workspace 依赖（核对 `crates/leowenya-gpu/Cargo.toml` 有 `zlib-rs.workspace = true`，没有则加）。Expected：`cargo check -p leowenya-gpu -p leowenya-hle -p leowenya` 通过。
- [x] **Step 3：菜单/CLI 入口**：按 Step 1 结论实现（victory 版语义：`menu.rs:1305-1342` export→`Saves\<stamp>.zip` beside game exe，stage→`import-pending`）。Expected：入口可达（菜单可见行或 `--help` 有子命令）。
- [x] **Step 4：settings 保留测试**：新增单测：`apply` 在目标已有 settings 时不覆盖（按 victory 语义构造 fixture）。Expected：`cargo test -p leowenya-gpu save_share` 全过。
- [x] **Step 5：提交**：`git add -A && git commit -m "feat: port save_share (save import/export)"`。Expected：`status` 干净。

### Task 7：验证（门禁 + 游戏 + 存档 round-trip）

**Files:**
- Modify：无（验证轮；修 bug 则另起 commit，注明 `fix:`）

**Interfaces:**
- Consumes：Task 6 完成的树
- Produces：验证结论（门禁输出、游戏截图/标题行、save round-trip 记录）

- [x] **Step 1：拷数据**：`%LOCALAPPDATA%\larp\data` → `%LOCALAPPDATA%\leowenya\data`（整目录复制，含 SettingsProfileSettings；只读源目录）。Expected：目标目录有 `7952987A`。
- [x] **Step 2：跑门禁**：Task 5 Step 5 四条 + `cargo xtask policy`。Expected：全 EXIT 0。
- [x] **Step 3：跑游戏**：release `leowenya.exe run "<exe>" --execute --console series-s`，后台跑至标题行稳定。Expected：`8 draws/frame`、0 dropped、请用户确认菜单可见。
- [x] **Step 4：save round-trip**：菜单/CLI EXPORT 得 zip → 删本地存档 → IMPORT → 重启 → 存档恢复。Expected：导入导出各一次成功，settings 未丢。
- [x] **Step 5：修与重验**：任一步失败则修代码（`fix:` commit），从 Step 2 重跑。Expected：最终全绿。

### Task 8：收尾（文档/bat/交付）

**Files:**
- Modify：`README.md`（origin 注释扩写：用法、数据目录、旧 `LARP_*` 忽略声明）、`G:\Leonida\玩GTA6-larp.bat` 或新建 `G:\Leonida\玩GTA6-leowenya.bat`（仓库外，不提交）
- Test：新 bat 一键启动到菜单

**Interfaces:**
- Consumes：Task 7 的验证结论
- Produces：commit `docs: leowenya base usage`；交付=本地 main（push 另需用户批准）

- [x] **Step 1：写 README 用法段**：构建命令、启动命令、数据目录位置、迁移步骤、旧 env 忽略声明。Expected：照文档能跑起来。
- [x] **Step 2：新 bat**：leowenya 版启动脚本（Series S + DLSS + FSR + overlay，日志独立文件）。Expected：一键到菜单。
- [x] **Step 3：最终全门禁**：Task 7 Step 2 再跑一遍。Expected：全绿。
- [x] **Step 4：提交**：`git add -A && git commit -m "docs: leowenya base usage"`。Expected：`status` 干净，`git log --oneline victory-base-final..HEAD` 展示全串。
