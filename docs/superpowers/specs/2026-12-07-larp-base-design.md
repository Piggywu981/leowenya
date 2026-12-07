# leowenya 换底座：以 larp 为 base 的特调版本

- 日期：2026-12-07
- 状态：待用户批准（批准后进入 writing-plans）
- 决策：B（改名，leowenya 是 larp 的特调版本）+ A1（原地替换，一次切干净）+ S1（底座用 DelusionFix 的 larp-src，fix 自带）+ 门禁 A（larp CI + xtask policy）

## Intent / Why

leowenya（`G:\Leonida\_port`，victory-NVIDIA fork）开屏菜单黑屏，translator→staging→VB→descriptor→root 签名全链路查过，bug 仍未定位。上游 larp（`G:\Leonida\_repos\larp`，larpcity/larp，HEAD 6ef5191）同 title 同存档渲染正常。与其继续啃 fork 的黑屏，不如把 leowenya 的底座换成能跑的 larp，再叠我们自己的东西。以后 leowenya = larp 底座 + leowenya 身份 + save_share。

## Goals

1. `_port` 树内容替换为 DelusionFix 的 `larp-src/`（来源：`G:\Leonida\_tmp\DelusionFix`，v1.5.1，拷之前必须先构建实测菜单正常；hash 记入 origin 注释；若跑不起来回退纯 larp HEAD），并全树改名为 leowenya 身份：
   - crate：`larp-*` → `leowenya-*`（10 个），app `larp` → `leowenya`，binary `leowenya.exe`
   - 代码路径：`larp_xxx::` → `leowenya_xxx::`（约 1400 处）
   - 环境变量：`LARP_*` → `LEOWENYA_*`（227 个 distinct，约 675 处引用）
   - 用户可见：`larp.exe`/`larp.toml`/文档/脚本/菜单文案中的 larp 字样
   - 数据目录：`%LOCALAPPDATA%\larp` → `%LOCALAPPDATA%\leowenya`（cache/data；env override 同步改名）
2. save_share（F1 存档导入导出，`_port` 现有 `crates/victory-gpu/src/save_share.rs` 797 行）移植到新树并可用。这是 leowenya 独有、larp 没有的唯一功能件。
3. 门禁（方案 A）：采用 larp 上游 CI（`cargo test --workspace` + `cargo check --workspace --features diagnostics` + `cargo build --release -p` + hygiene），加上从 victory 搬过来的 xtask policy（游戏字节永不进仓库）。AGENTS.md/CLAUDE.md 按新树改写。
4. 游戏验证：Series S 启动，开屏菜单可见，8 draws / 0 dropped（20 秒预算按暖缓存算；冷启动首次编译另计）。验证用 title：`G:\Leonida\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe`，`--console series-s`。
5. 旧 victory 代码保留在 git 历史里可查，不删除历史。开工前给 `a2724ed4` 打 tag `victory-base-final`；在 main 上继续提交；替换时保留 `docs/superpowers/`（本设计文档）。

## Non-goals

- 不保留 victory 的 F1 菜单定制、tablefill 移植、printer fix、host.rs 拆分（larp 原生已有或不需要）。
- 不设 upstream remote、不做后续 `git pull` 同步机制。上游再有好东西，手动对比搬运（tablefill 已验证这条路走得通）。
- 不新增 save_share 之外的新功能。
- DelusionFix 的 `larp-gpu-fixer/` 小工具与 `template/` 发行脚本第一批不搬（leowenya 继续用自己的 bat；底座跑稳后再定）。
- 不动 `G:\Leonida\_repos\larp`（对照组，保持 pristine）。
- 配置保持 env-only（`LEOWENYA_*`），不加 `leowenya.toml`。

## Anti-goals

- 半改名树（`LARP_*` 与 `LEOWENYA_*` 混用）= 失败。验收标准：`grep -ri larp` 全树只剩 allowlist 行（见 Constraints）。
- 丢 save_share 行为 = 失败（存档导入导出任一不可用即失败）。
- 污染用户现有 `%LOCALAPPDATA%\larp` 数据 = 失败。新旧目录必须隔离。

## Constraints

- 游戏本体字节永不进仓库（既有 asset policy 延续，xtask policy 按新树改写后执行）。
- `--locked`、pinned toolchain（1.98.1）、Windows-only，与现状一致。
- 改名 allowlist（`grep -ri larp` 允许残留）：指向Quarter上游出处的一处 origin 注释（README/docs 注明 base 来源 commit）、以及 Cargo.lock 中无法改名的第三方包名（如有）。其余出现在代码/文档/脚本/文案中的 larp/LARP 必须清零。
- 用户存档迁移：`%LOCALAPPDATA%\larp\data` → `%LOCALAPPDATA%\leowenya\data` 手动复制（含 SettingsProfileSettings，没有它 title 行为会退回 19 draws）。实现者验证时必须先做这一步，并在交付文档里写明。
- 启动脚本：更新 `G:\Leonida\玩GTA6-larp.bat` 为新 binary，或新建 leowenya bat；旧 bat 保留当备胎（实现者定其一，文档写明）。
- save_share 移植：在 larp 菜单里加最小的两个 F1 入口（EXPORT/IMPORT SAVE），属功能自带部分；USER/SCID 常量保留；用同一 title 测导入导出 round-trip。
- 数据隔离：纯手动复制，不写自动迁移代码；残留 `LARP_*` 环境变量直接忽略，文档说明。
- 改名验收扫描范围：全树除 `.git/target/worktrees/历史文档`；`.larp-root` 改名并同步改 policy 代码；`locales/shaders` 保留；`launcher/tools` 删。

## Approaches

- **A1 原地替换，一次切干净（已选）**：`_port` 内删除 victory 文件、拷入底座文件、全树改名、移植 save_share。以后跟上游断开，按需手动搬。符合"一切为了我们自己的仓库"。
- **A2 挂 upstream remote，改名当补丁叠（已否决）**：同步方便，但全树改名后每次上游更新都要 rebase 解冲突，长期负担重。用户否决。
- **S1 底座用 DelusionFix larp-src（已选）**：fix 自带，一次拷入。动手前先验证它能跑出菜单。
- **S2 larp HEAD + 逐个挑 fix（已否决）**：145 个文件手工合，工作量大数倍。仅 S1 跑不起来时启用。

## 用户已定事项

- 改名到 leowenya（crate/binary/环境变量/数据目录全改），leowenya 是 larp 的特调版本。
- A1 路线。
- 菜单用 larp 自带的，不搬 victory 菜单。
- 必须保留：save_share。

## 留给 builder 的事项

- 改名实施方式（建议：脚本批量替换 + `grep -ri larp` 验零；目录改名 `crates/larp-*`→`crates/leowenya-*`、`apps/larp`→`apps/leowenya`；Cargo.toml `[package] name` 与 workspace members；Cargo.lock 重生成）。
- Commit 切片（建议：① 纯 larp 树原样落库，便于与上游 diff；② 改名；③ save_share 移植；④ 文档/bat/policy）。
- save_share 移植触点：victory 版接在 victory-gpu + hle xgamesave wrapper + F1 菜单 + run.rs 调用处；larp 树对应位置（larp-gpu？larp-hle 的 xgamesave/settings/menu？）由实现者 survey 后定，最小侵入。
- xtask policy 与 AGENTS.md/CLAUDE.md 按新树改写（删 victory 特有条目：VICTORY_* 开关数、host.rs 行号引用等；保留 asset policy 硬约束）。
- `docs/` 中 victory 特有文档的去留（fiducial：与行为无关的 fork 文档删，通用设计文档留）。
- `.cmd`/`.ps1` 启动脚本与 Get-* SDK 脚本的去留与改名。
- 验证矩阵：clippy ×2、test workspace、policy、release 构建、Series S 实跑（菜单可见 + 8 draws）、save_share 导入导出各一次。
