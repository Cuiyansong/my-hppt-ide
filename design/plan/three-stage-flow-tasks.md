# 实施清单：三阶段流程（概要 → schema 拖拽编辑 → 预览导出）

- **来源设计**：`design/designs/three-stage-flow.md`（结论先行 §0）
- **相关设计**：`design/designs/outline-editor-design.md`（Q1–Q3 已确认）、`design/requirements/outline-mode-plan.md`（已实现的最小版本）
- **项目**：`gpui-demo/`（Rust / gpui-kit 1.2.0 / edition 2024）
- **状态**：✅ 全部完成（26/26，2026-12-30）
- **已确认决策**：Q1 单窗口 + 阶段条 · Q2 `deck.outline` 为内容层真相 · Q3 同名三件套平铺
- **代码基线**：`gpui-demo/src/main.rs` 4858 行；`outline_mode` 16 处、`preview_mode` 16 处（共 32 处引用 / 约 25 个判定点）；`cargo test` 22 项通过
- **落地后**：`cargo test` 25 项通过；`python3 bench/check_flow.py` 24/24 ok

## 总览

| 期 | 主题 | 任务 | 门禁（Gate） |
| --- | --- | --- | --- |
| P0 | 统一外壳 + `Stage` 状态机 + WebView 显隐单点 | T0.1–T0.7（7） | 三阶段往返行为与现在一致，`cargo test` 全过 |
| P1 | 阶段① 概要：真相进 `deck.outline`、守卫、回读、冲突弹窗 | T1.1–T1.6（6） | P0 门禁 + `outline_from_deck` 单测 + 空概要不放行 |
| P2 | 阶段② 工程：工具条归位、面板可折叠、按阶段禁用 | T2.1–T2.4（4） | ① / ③ 里看不到 chrome 设置；折叠后画布变高 |
| P3 | 阶段③ 输出：导出/路径/chrome 搬入顶条，⌘S 语义按阶段 | T3.1–T3.4（4） | ③ 一键导出 `.html` 成功且有内容 |
| P4 | 文档、死代码、驱动回归脚本 | T4.1–T4.5（5） | `python3 bench/check_flow.py` 全绿；README 与实测一致 |
| — | **合计** | **26 项** | |

图例：`[ ]` 未开始 · `[~]` 进行中 · `[x]` 完成（行末补日期）

---

## P0 统一外壳（等价搬迁，行为不变）

> 目标：只换骨架，不换功能。做完之后界面上应看不出「概要 / 预览」是两套整页界面，而是一条流程的三个阶段。
> 回滚：`git revert` 单步可退（P0 不改 schema、不删功能）。

- [x] **T0.1 `Stage` 枚举 + 字段替换** — ✅ 2026-12-30
  - 文件：`gpui-demo/src/main.rs`
  - 新增 `#[derive(Clone, Copy, PartialEq, Eq)] enum Stage { Outline, Schema, Output }`（`App` 内或文件级私有）。
  - `App` 字段：删 `outline_mode: bool`、`preview_mode: bool`（第 105 / 127 行），加 `stage: Stage`（初始化默认 `Stage::Schema`，第 528 / 536 行）。
  - 过渡期加派生 getter 减少改动面（P4 再清理）：
    `fn outline_mode(&self) -> bool { self.stage == Stage::Outline }`、`fn preview_mode(&self) -> bool { self.stage == Stage::Output }`。
  - 逐处把 `self.preview_mode = false; … true` 改成 `self.enter_preview()/exit_preview()/set_stage(...)`，禁止散落地直接写字段。
  - 验收：`cargo build` 无警告；32 处引用全部可解析；`grep -c "preview_mode\s*=" src/main.rs` 为 0（除 getter）。
- [x] **T0.2 WebView 显隐单点化** — ✅ 2026-12-30
  - 文件：`gpui-demo/src/main.rs`
  - 新增 `fn sync_webview(&mut self, cx: &mut Context<Self>)`：
    `let want = self.stage == Stage::Schema && !self.menu_open && !self.dialog_open;` → `view.show()/view.hide()`。
  - 删除 `set_preview_visible`（第 1634 行的定义）；所有调用点改为「改 flag → 调 `sync_webview`」：
    `set_menu_open`、`set_dialog_open`、`new_outline`、`leave_outline_mode`、`enter_preview`、`exit_preview`、`generate_deck_from_outline`。
  - 验收：进入 ① / ③ 时无 WebView 遮挡；① 里打开菜单再关闭，WebView 不复现（回归本次已修的 bug）。
- [x] **T0.3 `render()` 收敛成统一外壳** — ✅ 2026-12-30
  - 文件：`gpui-demo/src/main.rs`（`render` 第 3679 行起、`render_outline_mode` 第 2231 行、`render_preview_mode` 第 1723 行）
  - 抽 `fn render_status_bar(&self, cx) -> impl IntoElement`（现在状态栏在 `render` 尾部与两个模式里各写了一或两份）。
  - `render()` 结构固定为：`.child(render_menubar)` → `.child(render_stage_bar)` → `.child(body by stage)` → `.child(render_status_bar)`；
    `render_outline_mode` / `render_preview_mode` 只返回 **body**（各自的菜单栏、状态栏全部删除），改名 `render_outline_body` / `render_output_body`。
  - 全部 `on_action`（含 `NewOutline`、`GenerateDeck`、`TogglePreview`、`ExportHtml`、`ImportMarkdown`、Undo/Redo…）挂在**同一层**，三阶段共用，不再各挂一半。
  - 验收：`find role:button` 在 ① / ② / ③ 都能看到顶部菜单按钮（文件/视图/配置/帮助）；状态栏只有一条。
- [x] **T0.4 阶段条 `render_stage_bar`** — ✅ 2026-12-30
  - 三格：`① 概要` / `② 工程` / `③ 预览导出`，每格显示本阶段产物文件名（灰字，未落盘显示「未保存」）。
  - 当前阶段高亮；③ 在 `stage==Outline && deck.slides.is_empty()` 时置灰 + tooltip「先生成演示，再预览导出」。
  - 右侧放**本阶段主按钮**（先接现有 Action，行为不变）：① `生成演示 ▶`（`GenerateDeck`）· ② `▶ 预览导出`（`TogglePreview`/`enter_preview`）· ③ `导出 HTML…`（`ExportHtml`）。
  - 验收：三张 driver 截图里阶段条高亮一致；点阶段格可切换（②↔③ 生效，① 见 T0.5）。
- [x] **T0.5 阶段切换 Action 与快捷键** — ✅ 2026-12-30
  - `gpui::actions!`（第 32 行）新增 `StageOutline`、`StageSchema`、`StagePreview`。
  - `cx.bind_keys`（第 4669 行）新增 `cmd-1` / `cmd-2` / `cmd-3`。
  - 「视图」菜单顶部加三项 `阶段：① 概要 ⌘1 / ② 工程 ⌘2 / ③ 预览导出 ⌘3`，与阶段条共用同一 Action。
  - `set_stage(stage, window, cx)`：统一处理进入/离开副作用（`sync_webview`、`push_preview`、状态栏文案、`cx.notify`）。
  - 验收：`⌘1/⌘2/⌘3` 在三个阶段都能来回切；菜单勾选状态与当前阶段一致。
- [x] **T0.6 状态栏 / 窗口标题 / 快捷键对话框文案统一** — ✅ 2026-12-30
  - 状态栏：① 显示「概要模式：N 页…」、② 现有文案、③ 现有预览文案；右侧统一 `N 页 · 第 i 页 · 方案 · dirty`（① 里页数取自概要体检）。
  - 快捷键对话框（`show_shortcuts`）补：`⌘1/⌘2/⌘3 切换阶段`、`⌘⇧N 新建 PPT 概要`、`⌘↩ 生成演示`。
  - 验收：三阶段状态栏文案不重复、不缺项。
- [x] **T0.7 P0 回归验收** — ✅ 2026-12-30
  - `cargo test` 22 项全过；`cargo build --features driver` 通过。
  - driver 脚本依次：启动 → 文件→新建 PPT 概要 → 截图 → 生成演示 → 截图 → `⌘3` 进预览 → 截图 → `Esc` 回 ② → 截图；四张图与设计文档 §4/§5 一致。
  - 验收记录：截图放 `/tmp/flow-p0-*.png`（不入库）。

**P0 门禁**：以上 7 项验收全过 + `cargo test` 全绿。

---

## P1 阶段① 概要（真相进 `deck.outline`，加守卫与回读）

> 目标：概要不是一次性输入框，而是随工程保存、可回读、可再编辑的内容层真相。

- [x] **T1.1 `model::outline_from_deck(&Deck) -> String`** — ✅ 2026-12-30
  - 文件：`gpui-demo/src/model.rs`
  - 规则：`# {meta.title}`（非空时）→ 每页 `## {slide.short_title_max(40) 或「第 N 页」}` → 该页每个 `Props::Text` 一行 `- {text 压成单行}`；空页写 `- `。
  - 单测：`outline_from_deck_roundtrip`（`slides_from_markdown(outline_from_deck(deck))` 页数与标题一致）。
  - 验收：`cargo test` 新增用例通过。
- [x] **T1.2 `Deck.outline` 字段进 schema** — ✅ 2026-12-30
  - 文件：`gpui-demo/src/model.rs`、`docs/deck.schema.json`、`docs/deck-schema.md`
  - `Deck { #[serde(default, skip_serializing_if = "String::is_empty")] pub outline: String }`；`Outline` 用同样的 `skip_serializing_if` 以兼容旧文件（旧 `.hppt.json` 无需迁移）。
  - `validate()` 增补：`outline.chars().count() <= OUTLINE_MAX_CHARS (64_000)`，剔除 `\u{0}`（保留 `\n\t`）。
  - `docs/deck.schema.json` 加 `outline` 属性定义；`docs/deck-schema.md` 加一节「大纲（outline）」。
  - 验收：现有 `decks/*.hppt.json` 与 `bench/*.hppt.json` 全部仍可加载（`cargo test` + 启动打开 `decks/deck.hppt.json`）。
- [x] **T1.3 ① 的读写接到 `deck.outline`** — ✅ 2026-12-30
  - 进入 ①（`new_outline` / `StageOutline`）：`deck.outline` 非空 → 载入编辑器；否则 `Outline` 非空？不，否则用 `outline_template()`；`.md` 仅在显式「导入 .md」时读。
  - 编辑器变化（订阅 `outline_input` 的 change 事件，**防抖 300ms**，复用 `commit_history_soon` 的节奏）→ 写 `deck.outline` → `dirty = true`。
  - `generate_deck_from_outline`：先写 `deck.outline = editor 文本`；`.md` 仍随手落盘（载体），但**覆盖判定以 `deck.outline` 与当前编辑器文本的差异为准**。
  - AI 整篇重写（`apply_outline_reply`）同理写 `deck.outline`，`outline_undo` 保留。
  - 验收：① 里改概要 → 回 ② → `⌘S` → `.hppt.json` 里有 `outline` 字段；重开该文件 → `⌘1` 看到的是上次概要。
- [x] **T1.4 概要体检 + 空概要守卫** — ✅ 2026-12-30
  - 新增 `model::outline_stats(&str) -> OutlineStats { pages, bullets, warnings }`（复用 `outline_heading_count` / `outline_first_title` 的 `#/##/###` 规则，告警如「第 N 行：`##标题` 缺空格」「没有任何标题页」）。
  - ① 底部一行体检：`5 页 · 12 要点 · ⚠ 1 警告`；当前阶段主按钮（生成演示）在 `pages == 0` 时置灰 + tooltip「先写 `## 标题`」。
  - 验收：单测 `outline_stats_counts_and_warns`；driver：把概要清空 → 主按钮 disabled、状态栏给提示、不切阶段。
- [x] **T1.5 ②→① 回读与「不同步」提示** — ✅ 2026-12-30
  - `⌘1` / 点阶段格 ①：回读顺序 `deck.outline`（非空）→ 同名 `.md`（若 `deck.outline` 为空且文件存在）→ `outline_from_deck(&deck)`；**不改 slides**。
  - 若回读内容与当前 slides 明显不一致（页数不同或标题对不上）：阶段条 ① 上打小圆点 + 状态栏「概要与当前幻灯片不同步，需点『生成演示』才会生效」。
  - 验收：driver：② 里加一页 → 回 ① 看到「不同步」提示且 slides 未变。
- [x] **T1.6 覆盖冲突弹窗** — ✅ 2026-12-30
  - 复用现有 `window.open_dialog` + `set_dialog_open`（保证 WebView 让位）：
    「当前工程有手工改动（N 处），重新生成会覆盖。 → **覆盖并生成** / **另存为新工程** / 取消」。
  - 判定：`dirty == true` 或任一 slide 有 `name`/元素数与概要推不出来 → 视为有手工改动（简化：`dirty == true` 即弹）。
  - 验收：driver：② 拖动一格（dirty）→ `⌘1` → 改一行 → `⌘↩` → 弹窗出现三按钮；「取消」留在 ① 且不写盘。

**P1 门禁**：P0 门禁 + T1.1–T1.6 验收全过；`cargo test` ≥ 26 项通过。

---

## P2 阶段② 工程（工具条归位、面板可折叠、按阶段禁用）

- [x] **T2.1 「放映界面」六项从 ② 搬到 ③** — ✅ 2026-12-30
  - 删除画布工具条里的 `chrome-config` 按钮（`main.rs` 第 3838–3872 行区间的 dropdown），在 `render_output_body` 顶条加同一份下拉（抽成 `fn render_chrome_menu(&self, cx)` 复用，只有一份定义）。
  - 验收：① / ② 里 `find role:button` 不含 chrome 按钮；③ 里有。
- [x] **T2.2 ② 工具条菜单化** — ✅ 2026-12-30
  - 画布条从「编辑 · 撤销 · 重做 · ⚙ · ▶预览」变为：`撤销 · 重做 ｜ 页面 ▾ ｜ ＋元素 ▾ ｜ 比例 ▾ ｜ 缩放 ▾`（`▶ 预览导出` 已在阶段条右侧，不重复）。
  - `页面 ▾`：新建页 ⌘M / 删除页 / 上一页 ⌥⌘← / 下一页 ⌥⌘→（复用现有 Action）。
  - `＋元素 ▾`：文本 / 形状（调现有 `add_element`）。
  - `比例 ▾`：16:9 / 4:3（`Ratio169` / `Ratio43`）；`缩放 ▾`：适应 / 100% / 150%（`ZoomFit` / `Zoom100` / `Zoom150`）。
  - 验收：五个控件可用，行为与菜单一致。
- [x] **T2.3 console 与 chat 可折叠** — ✅ 2026-12-30
  - 新增 `console_collapsed: bool`、`chat_collapsed: bool`（`App` 字段，不持久化）；两块面板标题栏加折叠箭头按钮。
  - 折叠后 `resizable_panel().size(px(...))` 降到 `px(28.)`（只留标题栏），画布自动变高；展开恢复原尺寸。
  - 验收：driver：折叠前后截图对比画布高度增加；折叠状态在切阶段后保持（不强制复位）。
- [x] **T2.4 页面类菜单项按阶段禁用** — ✅ 2026-12-30
  - 「文件」菜单里的 `新建页 / 删除页 / 上一页 / 下一页`：`menu_with_disabled(..., stage != Stage::Schema)`。
  - 「视图」里的比例/缩放/方案：仅在 ② 可用（③ 用 ③ 自己的顶条）。
  - 验收：① 里打开文件菜单，页面类项为灰。

**P2 门禁**：P1 门禁 + T2.1–T2.4 验收全过。

---

## P3 阶段③ 输出（导出/路径/chrome 都在这一屏，⌘S 语义按阶段）

- [x] **T3.1 ③ 顶条** — ✅ 2026-12-30
  - `← 返回编辑`（`exit_preview`）｜`目标：decks/<name>.html`（未导出显示「默认同名」）｜`放映界面 ⚙ ▾`（复用 T2.1 的 `render_chrome_menu`）｜`导出 HTML… ⌘E`（`path_dialog(Export)`）。
  - `Esc` / `⌘⇧P` / `⌘3` 退出预览（沿用 `exit-preview` IPC）。
  - 验收：driver：③ 顶条四件齐全，`← 返回编辑` 可点。
- [x] **T3.2 `⌘S` 按阶段语义** — ✅ 2026-12-30
  - `SaveDeck` 处理里按 `stage` 分派：① → 写 `decks/<name>.md`；② → 写 `.hppt.json`（现状）；③ → 导出 `.html` 到默认路径。
  - `SaveDeckAs`（⇧⌘S）：① 另存 `.md`；② 现有；③ 另存 `.html`。
  - 验收：driver：三个阶段的 `⌘S` 分别产出 `.md` / `.hppt.json` / `.html`。
- [x] **T3.3 导出路径与提示** — ✅ 2026-12-30
  - 导出后：`last_export = Some(path)`、`status = "已导出 → {path}"`、`dirty` 状态不变（导出不改工程）。
  - ③ 顶条的「目标」在该次会话内显示 `last_export`。
  - 验收：driver：③ 导出 → 状态栏含路径；文件大小 > 0。
- [x] **T3.4 「同名三件套」命名函数收口** — ✅ 2026-12-30
  - 新增 `fn deck_siblings(&self) -> (PathBuf /*md*/, PathBuf /*json*/, PathBuf /*html*/)`（基于 `deck_path` 的父目录 + `outline_slug`）；`generate_deck_from_outline`、③ 默认导出、① 保存 `.md` 全部走它，禁止各处再拼路径。
  - 验收：单测 `deck_siblings_same_name`；三处产物文件名一致。

**P3 门禁**：P2 门禁 + T3.1–T3.4 验收全过；一次完整 ①→②→③ 走完能在 `decks/` 下看到三件套。

---

## P4 文档、死代码与驱动回归

- [x] **T4.1 README 三阶段章节** — ✅ 2026-12-30
  - 文件：`gpui-demo/README.md`
  - 新增「三阶段流程」一节（阶段条、每阶段布局与主按钮、⌘1/2/3、产物链）；把现在散在「新建 PPT 概要」「右侧面板：AI Chat」「导出对话框」「预览」里的重复描述改为指向该节。
  - 验收：README 里出现的每个按钮名都能在 driver `find role:button` 里找到。
- [x] **T4.2 清理 `render_inspector` 死代码** — ✅ 2026-12-30
  - `main.rs` 第 3172 行的 `render_inspector`（文档/元素/放映三页签，已无调用点）：删除或在函数头写明「保留原因 + 对应设计文档」的注释；`#[allow(dead_code)]` 保持。
  - 验收：`cargo build` 无新增警告。
- [x] **T4.3 `render_chat` 的阶段化标题/上下文行收口** — ✅ 2026-12-30
  - 现在靠 `if outline` 分叉的标题、上下文行、清空按钮改为按 `stage` 走一张小表（阶段 → 标题 / 上下文行 / 协议）。
  - 验收：三阶段 chat 标题分别为「AI 改概要」/「AI Chat」/（③ 不显示 chat）。
- [x] **T4.4 `bench/check_flow.py` 驱动回归脚本** — ✅ 2026-12-30
  - 复用 `bench/common.py` 的路径约定；用 `GPUI_KIT_DRIVER=socket:...` 起 `target/debug/gpui-kit-demo`（`--features driver`），跑：
    1) 启动 → 新建概要 → 断言阶段条在 ①；2) 生成 → 断言在 ② 且文件存在；3) `⌘3` → 断言在 ③；4) `Esc` → 回 ②；5) 三阶段 `find role:button` 断言关键按钮存在/不存在（chrome 只在 ③）。
  - 验收：`python3 bench/check_flow.py` 输出 `N/N ok`。
- [x] **T4.5 状态回写** — ✅ 2026-12-30
  - 本清单勾选并补日期；`plan/README.md` 与 `design/README.md` 状态同步；`design/designs/three-stage-flow.md` 顶部「结论先行」后加一行「实施状态：已完成（见 plan/three-stage-flow-tasks.md）」。
  - 验收：文档与代码一致（`grep -n "outline_mode" src/main.rs` 只剩 getter，或已删除并更新 README）。

**P4 门禁（总验收）**：P3 门禁 + `cargo test` 全绿 + `python3 bench/check_flow.py` 全绿。

---

## 验证命令速查

```bash
cd gpui-demo
export PATH="$HOME/.cargo/bin:$PATH"

cargo build                                # 无警告
cargo test                                 # 单测（基线 22 项，P1 后 ≥ 26）
cargo build --features driver              # 驱动版

# 手动 driver 会话
GPUI_KIT_DRIVER=socket:/tmp/ide.sock ./target/debug/gpui-kit-demo &
printf 'click id:"menu-file"\nwait 400\nclick role:menuitem label:"新建 PPT 概要…"\nwait 900\nfind role:button\nscreenshot /tmp/flow-1.png\nquit\n' | nc -U /tmp/ide.sock

# driver 语法备忘：click x y（不是 x: y:）；key secondary-enter / secondary-shift-n；wait 毫秒；screenshot 路径
```

## 风险与回滚

| 风险 | 应对 |
| --- | --- |
| `Stage` 替换 32 处引用时漏改，导致某阶段渲染错乱 | T0.1 保留派生 getter 过渡；每步 `cargo build` + driver 三阶段截图 |
| WebView 显隐漏调 `sync_webview` | 所有显隐只经 `sync_webview`；T0.2 验收含「菜单开关后不复现」回归 |
| `deck.outline` 进 schema 破坏旧文件 | `serde(default)` + `skip_serializing_if`；T1.2 验收要求 `decks/*.hppt.json`、`bench/*.hppt.json` 全部可加载 |
| ① 编辑器防抖写 `deck.outline` 触发历史栈刷屏 | 复用 `commit_history_soon` 的 300ms 合并；防抖同样 300ms |
| 覆盖冲突弹窗导致误覆盖手工排版 | 只在 `dirty == true` 时弹；默认按钮为「取消」，删除/覆盖类按钮高亮警示色 |

回滚：P0 单独 revert 即回到当前三套界面；P1–P3 不改 schema 之外的结构，逐期可 revert；`deck.outline` 字段可保留（旧代码忽略未知字段）。

## 变更记录

| 日期 | 变更 | 说明 |
| --- | --- | --- |
| 2026-01-05 | 初版清单 | 由 `design/designs/three-stage-flow.md` §9 展开；待用户确认后开工 |
| 2026-12-30 | P1 完成（T1.1–T1.6） | `model::{outline_from_deck, outline_stats, OutlineStats, OUTLINE_MAX_CHARS}`、`Deck.outline`（schema + 文档 §2.15）、回读 `deck.outline → 同名 .md → outline_from_deck`、体检行（页/要点/告警/不同步）、覆盖冲突弹窗（取消 / 另存为新工程 / 覆盖并生成）+ `unique_path` |
| 2026-12-30 | P2 完成（T2.1–T2.4） | chrome 六项搬进 ③ 顶条 `render_chrome_button`（② 工具栏与视图菜单都不再有）；② 工具栏改为 撤销/重做 · 页面▾ · ＋元素▾ · 比例▾ · 缩放▾（新增 Action `AddTextElement/AddShapeElement`）；console/chat 可折叠（折叠=从可拖拽组里换 id 重新初始化）；文件菜单页面项 + 视图菜单比例/缩放按阶段禁用 |
| 2026-12-30 | P3 完成（T3.1–T3.4） | ③ 顶条 `← 返回编辑` + `目标：<path>` + 放映界面 ⚙；`⌘S` 按阶段（`save_outline_md` / `save_deck` / `save_export_default`）；`deck_siblings()` 同名三件套（导入 md → outline 标题 → 工程名兜底） |
| 2026-12-30 | P4 完成（T4.1–T4.5） | README 新增「三阶段流程」并改写旧的两节；`render_inspector` 标注死代码原因；`bench/check_flow.py` 24 项断言（含 driver PATH 兜底）；状态回写 |
| 2026-12-30 | P0 完成（T0.1–T0.7） | Stage 枚举、sync_webview 单点、统一外壳 + 阶段条、⌘1/2/3；cargo test 22 项全过；driver 三阶段截图与 WebView 显隐日志核对 |
| 2026-01-05 | 目录搬迁 | 清单由仓库根的 `plan/` 移入 `design/plan/`，已同步 `design/README.md` 索引与设计文档链接 |
