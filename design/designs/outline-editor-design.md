# 设计：大纲（Outline）的数据模型、编辑器、AI 对话与同步

（需求文档已删除；本文档自包含描述设计）

**已定决策**（用户确认，全文按此展开）：

| # | 决策 | 含义 |
| --- | --- | --- |
| Q1 | 层级兼容现状 | `#/##/###` 各起一页；`####` 只做页内小节；`>` 备注、`---` 分页为新增语法 |
| Q2 | 同步显式确认 | 大纲改动**不自动**动 `deck.slides`；点「应用为幻灯片」→ 计划预览（新增/更新/删除/重排）→ 确认 → 执行 |
| Q3 | AI 先预览后应用 | 回复里的 ```markdown 块入 `pending_outline`，差异预览后点「应用到大纲」才写回 |

> 一句话架构：**大纲是内容层的真相（Markdown 文本），幻灯片是呈现层的真相（元素 JSON）。**
> 两层之间只有一条单向显式通路：`大纲 --[apply_outline 同步计划，确认后]--> deck.slides`，
> 反向 `deck.slides --[outline_from_deck]--> 大纲` 只在用户点按钮时执行，绝不在后台自动回写。

---

## 1. 模块划分与文件触碰清单

| 文件 | 改动 | 说明 |
| --- | --- | --- |
| `gpui-demo/src/outline.rs`（新建） | 解析 / 序列化 / 同步计划 | **纯函数、无 UI 依赖、可单测**：`parse_outline` / `outline_from_deck` / `plan_sync` / `apply_sync` |
| `gpui-demo/src/model.rs` | `Deck.outline`、`Deck.outlineSource`、`Slide.outlineKey`，`validate()` 长度上限 | 3 个字段都 `#[serde(default, skip_serializing_if = ...)]` |
| `gpui-demo/src/main.rs` | 中间区视图切换、大纲编辑控件、操作条、菜单项、Chat 大纲模式、`apply_reply_markdown` | 主要是新增，旧的 `import_markdown_from` 改为「写大纲 + 可选应用」 |
| `docs/deck.schema.json` | 新增 `outline` / `outlineSource` / `slide.outlineKey` 定义 | `main.rs` 用 `include_str!` 内嵌，改完即生效 |
| `docs/deck-schema.md` | 新增一节「大纲（outline）」 | 说明字段、方言语法 |
| `gpui-demo/README.md` | 新增「大纲视图 / AI 大纲模式」章节 + 结构表行数 | 与现有风格一致 |
| `bench/check_outline_editor.py`（新建） | 驱动真实窗口走 A1 / A7 | 复用 `bench/common.py` 与 `driver` 特性 |

**回滚策略**：字段全带 `serde(default)` + `skip_serializing_if`，旧文件天然兼容；`outline.rs` 独立，
若 UI 方案被推翻，删除视图与菜单项即可保留模型层。整体可通过 `git revert` 单步回滚（一个 PR 一条分支）。

---

## 2. 数据模型

```jsonc
// Deck
{
  "version": 1,
  "meta": { "title": "…" },
  "outline": "# 2025 年度复盘\n\n## 关键结论\n- 收入 +18%\n> 这页要强调增速\n",
  "outlineSource": "复盘.md",          // 仅记录来源文件名，可空
  "slides": [ … ]
}

// Slide（新增一个字段）
{ "id": "s1", "outlineKey": "关键结论", "name": "关键结论", … }
```

- `outline: String`（默认 `""`，空则不序列化）：**唯一真相字段**，不做结构化持久化 —— 避免「结构化大纲 + Markdown 大纲」双真相。
- `outlineSource: String`（默认 `""`，空则不序列化）：仅用于 UI 展示「来源：复盘.md」与默认 `deck_path` 推导。
- `slide.outlineKey: String`（默认 `""`，空则不序列化）：上次应用时该页对应的**大纲标题文本**。
  用于「标题被改 → 认出是同一页而不是删+建」，从而保留元素排版；页被手工新增时为空串。
- `validate()` 增补：`outline` 字符数 ≤ `OUTLINE_MAX_CHARS = 64_000`（超出拒绝保存并提示），
  剔除 `\u{0}` 等控制字符（保留 `\n\t`）。其余校验不变。
- 导出不受影响：`render.rs` 不读 `outline`，导出件里没有任何大纲残留。

**为什么不用 `ops` 之外的第二个结构化模型**：字数/层级/顺序都在人类可读文本里，
AI 也好改，diff 也直观，符合项目「JSON 是唯一真相但字段尽量少」的取向。

---

## 3. Markdown 方言与解析

### 3.1 解析模型

```rust
pub struct OutlineDoc {
    pub title: Option<String>,           // 第一个 `# `（唯一）
    pub slides: Vec<OutlineSlide>,
    pub warnings: Vec<String>,           // 「第 12 行：标题缺少空格」等
}
pub struct OutlineSlide {
    pub title: String,
    pub level: u8,                       // 2 = ##, 3 = ###, 0 = 由 `---` 产生的无标题页
    pub body: Vec<String>,               // 正文行（含 `####` 小标题、列表，保持原样）
    pub notes: Vec<String>,              // `>` 开头的备注行（去掉 `> `）
    pub forced_break: bool,              // 由 `---` 分页
}
```

规则（按行扫描，一次线性）：

1. `^\s{0,3}#{1,6}\s+title$` → 标题行；`#{1,3}` 起新页（`#` 同时填 `doc.title`，若已有 `title` 则按 `##` 处理），`#{4,6}` 追加为正文行（去掉多余 `#`，渲染时由 `make_slide` 当普通文本）。
2. `^\s{0,3}>\s?(.*)$` → 备注行，进当前页 `notes`；当前页不存在则进 `warnings`。
3. `^\s{0,3}(-{3,}|\*{3,})$` → 强制分页：结束当前页并标记 `forced_break`，下一页是 `level = 0` 的无标题页（标题取正文首行前 20 字）。
4. 其余行 → 当前页 `body`；当前页不存在（标题前的文字）→ 忽略并写 `warnings`（与现有行为一致）。
5. 首尾空行裁剪，页内连续空行压成一行。
6. 不解析行内 Markdown（`**`/`*`/`` ` `` 原样保留），与现有渲染一致。

### 3.2 反序列化（幻灯片 → 大纲）

```rust
pub fn outline_from_deck(deck: &Deck) -> String
```

- `# {deck.meta.title}`；
- 每页：`## {slide.name 或 首个文本元素首行 或 "第 N 页"}`（`layout == "cover"` 的首页用 `#`？→ 直接用 `##`，保持结构平坦）；
- 正文：`Slide::text_for_edit(1)`（正文框）逐行加 `- ` 前缀（已是 `- ` 的行不加）；
- 备注：`slide.notes` 逐行加 `> ` 前缀；
- 页与页之间空一行。

**幂等性要求**：`parse_outline(outline_from_deck(deck))` 的标题/正文行数应与原 deck 对应一致（写测试固定）。
不要求严格 round-trip（元素的坐标/样式不在大纲里）。

---

## 4. 同步：`plan_sync` / `apply_sync`

### 4.1 同步计划

```rust
pub struct SyncPlan {
    pub ops: Vec<SyncOp>,        // 按执行顺序
    pub warnings: Vec<String>,
}
pub enum SyncOp {
    Keep { slide: usize, updates: SlideUpdate },   // 页面保留（元素不动）
    Create { node: usize },                        // 新建页
    Delete { slide: usize },                       // 删除页
    Move { slide: usize, to: usize },              // 顺序调整
}
pub struct SlideUpdate {
    pub title: Option<String>,     // 只改标题文本元素
    pub body: Option<String>,      // 只改正文文本元素
    pub notes: Option<String>,     // slide.notes
    pub outline_key: String,       // 新 outlineKey
}
```

### 4.2 匹配算法（O(n·m)，页数很小）

1. 解析大纲 → `nodes`（顺序数组）。
2. 建索引：`by_key: 标题 → slide 下标`（用 `slide.outlineKey`，为空时回退 `slide.name` / 首个文本首行）；
   `used: HashSet<usize>`。
3. 逐个 node 按顺序：
   - 命中 `by_key` 且未使用 → `Keep`：比较 `title` / 正文首行集合 / `notes`，只把**不同的**字段写进 `SlideUpdate`。
     正文差异判定：把 node 的 `body` 与 `slide.text_for_edit(1)` 逐行比较（忽略首尾空行）。
   - 未命中 → `Create`。
4. 剩余未使用的 slide → `Delete`。
5. 顺序：若 `Keep`/`Create` 的最终顺序与现有下标顺序不一致 → 生成 `Move`（或干脆按计划重建 `slides` 数组顺序，等价实现，更简单）。

**排版保护**：`Keep` 只改文本元素的 `props.text` 与 `slide.notes`，**不碰 `frame` / `style` / `classes` / `step` / `uid` / `action`**，
所以用户排好的版不会丢（对应验收 A3）。

### 4.3 应用

```rust
pub fn apply_sync(deck: &mut Deck, doc: &OutlineDoc, plan: &SyncPlan)
```

- 删除：从后往前 `remove`；新建：`make_slide("content", &next_slide_id(), title, body)` 后写入 `outline_key`;
  更新：写文本/备注；最后按 `plan` 重排 `slides` 顺序。
- `deck.meta.title`：若 `doc.title` 存在且非空则更新（用户可在大纲第一行改标题）。
- 应用后 `dirty = true`、`pending_load_sync` 走现有刷新路径（`push_preview` + 列表刷新）、`commit_history_soon` 自动记一步历史。
- **确认交互**：`Apply` 前先弹对话框列出计划摘要「新增 2 页 / 更新 3 页 / 删除 1 页 / 顺序调整」，
  带「删除」时高亮；确认后才执行（`window.open_dialog` + 现有 `set_dialog_open` 让 WebView 让位）。

### 4.4 边界

| 情况 | 行为 |
| --- | --- |
| 大纲为空 | 「应用」置灰，提示「大纲为空，先写 `## 标题` 或导入 .md」 |
| 大纲没有标题（只有 `---` 分页） | 每个 `---` 段生成无标题页（标题取正文首行），至少 1 页 |
| `deck.slides` 为空 | 全部 `Create`，即「新建大纲 → 生成幻灯片」 |
| 大纲解析出 0 页 | 不改 deck，状态栏提示（与现有 `import_markdown` 文案一致） |
| 手写的 `outlineKey` 重复 | 用「先到先得 + 未匹配的走 Create」，并在计划 `warnings` 里提示 |

---

## 5. UI 设计

### 5.1 整体布局（中间区加视图切换）

```
┌────────────┬──────────────────────────────────────────┬──────────────┐
│ 幻灯片 12  │  [画布] [大纲]      ⌘Z ↶ ⌘⇧Z ↷  ⚙  ▶ 预览 │  AI Chat     │
│ 1. 封面    ├──────────────────────────────────────────┤  [大纲] 上下文 │
│ 2. 关键…   │  大纲视图（进入时隐藏 WebView）             │  …对话…      │
│ …          │  ┌───────────────┬──────────────────┐   │              │
│            │  │ Markdown 编辑  │ 结构预览           │   │  ┌────────┐  │
│            │  │ # 年度复盘     │ 共 5 页            │   │  │润色 精简│  │
│            │  │ ## 关键结论    │ 1. 关键结论 · 3 要点│   │  │扩写 拆页│  │
│            │  │ - 收入 +18%    │ 2. …               │   │  └────────┘  │
│            │  │ > 强调增速     │ ⚠ 第 12 行 标题缺少空格│   │  [输入框]     │
│            │  └───────────────┴──────────────────┘   │              │
│            │  [应用为幻灯片] [从幻灯片生成大纲] [保存]    │              │
│            ├──────────────────────────────────────────┤              │
│            │  样式 / 脚本 控制台（仅画布视图显示）        │              │
└────────────┴──────────────────────────────────────────┴──────────────┘
```

- **左栏不动**（仍是幻灯片列表，导航一致）。
- 中间区标题栏（现有的 `编辑  … 撤销/重做/⚙/▶预览` 那一条）左侧加分段按钮 **「画布 | 大纲」**。
- 新增状态：`editor_view: enum { Canvas, Outline }`（`App` 字段，不持久化）。
- **WebView 显隐**：`Canvas` → 显示（`set_preview_visible(true)`）；`Outline` → 隐藏（`false`）。
  这正好复用现有 `set_preview_visible` 里「请求值 ∧ 没有菜单/弹窗盖在上面」的逻辑，把 `editor_view` 作为第三个输入；
  切回 `Canvas` 时若 WebView 被重新挂载，走现有 `ready` IPC → `push_preview` 重推当前页（无需整页重载）。
  退出大纲视图时 `push_preview` 一次，保证内容是最新 deck。
- **控制台**（CSS/JS）只在画布视图显示（保持中间区高度给编辑器）。

### 5.2 大纲编辑器控件选型

| 方案 | 优 | 劣 | 结论 |
| --- | --- | --- | --- |
| `Textarea`（`TextareaState`） | 已在用（`el_text_input`），API 熟 | 无语法高亮、无行号；大文本性能一般 | 备选（P1 可先用它落地） |
| `Editor`（`EditorState::new(window, cx).language("markdown")`） | 语法高亮（`syntect` 已开）、行号、折叠、多光标 | 需确认 IME、`on_change` 事件形态、`h()` 高度控制 | **推荐**（P2 切到它） |

具体用法（已核对 gpui-component 1.2.0 源码）：
`cx.new(|cx| EditorState::new(window, cx).language("markdown"))` → `Editor::new(&state).h(px(...))`；
订阅状态变化写回 `deck.outline`（防抖 120ms）→ `dirty = true` → 触发历史合并（现有 300ms 机制）。
**先写 `Editor`，若中文输入法实测有问题就退回 `Textarea`（同一份数据流，只换控件）。**

### 5.3 结构预览

`parse_outline` 的结果直接渲染（纯 GPUI `v_flex` + `Label`）：
页号 + 标题 + 要点计数 + 备注标记；`warnings` 用主题色高亮。
**不引入 WebView 预览**（否则又要处理遮挡/缩放），结构与「页列表」一致即可满足「看得见大纲变成什么」。

### 5.4 操作条

| 按钮 | 行为 |
| --- | --- |
| `应用为幻灯片` | `plan_sync` → 确认对话框 → `apply_sync` → `push_preview`（大纲为空时置灰） |
| `从幻灯片生成大纲` | `outline_from_deck` → 覆盖编辑器内容（可撤销；若当前大纲非空先确认） |
| `AI 润色…` | 展开 Chat 面板快捷指令（或直接把焦点给 Chat 输入框并加「大纲」上下文） |
| `保存` | 现有 `save`（✎大纲随工程一起存） |

菜单项：`文件 → 导入 Markdown 大纲…`（改为写大纲 + 切大纲视图 + 提示「点『应用为幻灯片』生成页」）、
`文件 → 新建大纲`、`文件 → 从幻灯片生成大纲`。
动作/快捷键：新增 `NewOutline`（不占 ⌘）、`ApplyOutline`（可绑 `⇧⌘↩`），走现有 `actions!` + `PopupMenu::menu`。

---

## 6. AI Chat 大纲模式

### 6.1 上下文与提示词

- `chat_ctx_mode: enum { Deck, Outline }`（默认 `Deck`，兼容现状）。面板标题下一个开关/chip：`上下文：大纲`。
- 大纲模式上下文（`build_outline_context`）：

```
【大纲语法】# 文档标题；## / ### 各起一页；#### 页内小节；- 要点；> 演讲者备注；--- 分页
【要求】只输出一份完整的新大纲 Markdown，用 ```markdown 代码块包裹；不要输出幻灯片 JSON。
【当前大纲】
```markdown
<deck.outline>
```
```

- 不做全量 deck 注入（省 token）；若用户同时要看页级细节，改回「工程上下文」模式。
- **修改现有**：`build_chat_context` 保持不动；`send_chat` 里按 `chat_ctx_mode` 选择上下文；`OPS_GUIDE` 仅 `Deck` 模式附加。

### 6.2 回复处理（两条协议并存）

```rust
// Deck 模式（现状，不改）
apply_reply_ops(&mut deck, current, &text) -> (shown, notice, changed)

// Outline 模式（新增）
extract_markdown_block(&text) -> Option<(String /*markdown*/, String /*正文*/)>
```

- 抽取第一个 ```markdown（或 ```md）围栏块，作为**候选大纲**存入 `pending_outline: Option<PendingOutline>`
  （`{ text, source_msg_idx }`）——**不直接改 `deck.outline`**。
- 面板里对该消息追加一行操作：`差异预览`（展开 `line_diff(deck.outline, candidate)`：`+`/`-` 行着色计数）
  + `应用到大纲` + `放弃`（对应验收 A6）。
- 点「应用到大纲」→ `deck.outline = candidate` → `dirty = true` → 刷新编辑器内容（`set_value`）→ 历史记一步；
  若此时在大纲视图，结构预览立即刷新。
- 兼容：若模型没按格式输出（无围栏块）→ 只显示正文 + 提示「未找到 markdown 代码块，可让 AI 重新输出」。
- 扩展 `ops` 协议（可选，P3 之后）：`{"op":"set_outline","markdown":"…"}`，
  让 Deck 模式下的 AI 也能改大纲；实现代价极小（`apply_one_op` 加一个分支）。

### 6.3 快捷指令

固定在 Chat 面板底部（大纲模式可见）的 chip 行，点击即发送预置 user 消息：
`润色全文`、`精简到指定页数`、`扩写`、`拆分为多页`、`合并相邻页`、`统一标题层级`、`补充演讲者备注`。
**选中片段润色**（可选，P4）：`EditorState` 支持读取选区；若有选区，prompt 里带「只改这一段，其余原样输出」。

---

## 7. 状态流与历史

```
编辑大纲（Editor on_change, 120ms 防抖）
   → deck.outline（内存）
   → dirty = true
   → commit_history_soon（300ms 合并一步）→ undo_stack 快照（含 outline）
   → 结构预览重算（parse_outline）

AI 候选 → pending_outline → [应用] → deck.outline（同上一步）

[应用为幻灯片] → plan_sync → 确认 → apply_sync（只改 slides + meta.title）
   → dirty → push_preview → 控制台/画布刷新
```

- 因为整份 `Deck` 快照就是历史单元，**大纲和幻灯片天然在同一步撤销里**（验收 A4）。
- `sync_all_inputs`（换文件时重建输入框）要新增同步大纲控件内容；`pending_load_sync` 复用。
- 切换页/选中元素的 IPC **不受影响**（大纲视图下 WebView 隐藏，不会有 IPC 进来）。

---

## 8. 风险与对策

| 风险 | 影响 | 对策 |
| --- | --- | --- |
| 大纲覆盖用户手排的排版 | 高 | `Keep` 只改文本/备注；应用前给计划确认；整步可撤销（A3/A4 验收） |
| WebView 遮挡 / 切回黑屏 | 高（A1 已知） | 进大纲视图 `set_preview_visible(false)`；切回 `push_preview` + `ready` IPC 重推；`bench/check_outline_editor.py` 回归 |
| `Editor` 的中文输入法/事件形态未知 | 中 | P1 先用 `Textarea` 打通数据流；P2 换 `Editor` 时实测 IME，坏就退回 |
| 大纲 diff 的匹配误判（重命名 → 删+建） | 中 | 先 `outlineKey` 精确匹配；无法匹配的 `Create`/`Delete` 都在确认框里可见 |
| 大纲很长 → token 超限 | 中 | `OUTLINE_MAX_CHARS = 64k`；超 `CHAT_CONTEXT_MAX_CHARS` 时截断并在上下文里标注（现有机制） |
| 历史栈被逐字敲字刷爆 | 中 | 复用现有 300ms 合并；编辑器 on_change 只写内存 |
| 大纲与幻灯片「谁改谁」的双向漂移 | 中 | 单一方向：手动编辑只改大纲，`应用` 才动幻灯片；反向只在按按钮时执行 |

---

## 9. 分阶段实施

| 阶段 | 内容 | 产出/验证 |
| --- | --- | --- |
| **P0** | 本文档（已完成） | `design/designs/outline-editor-design.md` |
| **P1** | 模型层：`Deck.outline/outlineSource`、`Slide.outlineKey`、`outline.rs`（parse / outline_from_deck / plan_sync / apply_sync）、schema 与文档同步 | `cargo test` 单测（解析各语法、反序列化、同步计划、validate 上限） |
| **P2** | UI 骨架：`Canvas｜Outline` 视图切换 + WebView 显隐、`Textarea` 编辑 + 结构预览 + 操作条、菜单项、确认对话框 | 手动跑 A1/A3/A4/A7；加 `bench/check_outline_editor.py` |
| **P3** | AI：Chat 大纲模式 + 上下文 + 快捷指令 + markdown 提取 + 差异预览/应用 | 手动跑 A5/A6/A8 |
| **P4** | 打磨：换 `Editor` + 语法高亮 + 行号、选区润色、`set_outline` op、README/文档补全 | IME 实测；A9/A10 全绿 |

**P1 单测清单**（`outline.rs` 内 `#[cfg(test)]`）：
1. `parse_outline`：`#/##/###` 起页、`####` 并入正文、`-` 要点、`>` 备注、`---` 分页、标题前文字 → warning、空输入 → 0 页。
2. `outline_from_deck` → `parse_outline` 幂等（标题集与要点行集一致）。
3. `plan_sync`：全新建、全保留、标题改名（Keep + 更新标题）、删一页、调顺序、重复标题。
4. `apply_sync`：`Keep` 页的 `frame/style/classes/step/action` 与执行前**逐字段相等**。
5. `validate()`：`outline` 超 `OUTLINE_MAX_CHARS` 被拒。

---

## 10. 代码触点（P1 需要改的具体位置）

- `gpui-demo/src/model.rs`
  - `Deck` 加 `outline` / `outline_source`（`#[serde(default, rename = "outlineSource", skip_serializing_if = "String::is_empty")]`）
  - `Slide` 加 `outline_key`（`rename = "outlineKey"`）
  - `validate()` 增补上限与非法控制字符；`new_deck()` 保持 outline 为空
  - 旧的 `slides_from_markdown` 改为 `outline::parse_outline` 的薄包装或直接迁移（保留函数名以免破坏单测/别处调用）
- `gpui-demo/src/main.rs`
  - `mod outline;`
  - `App` 加 `editor_view: EditorView`、`outline_editor: Entity<EditorState|TextareaState>`、`pending_outline: Option<PendingOutline>`、`chat_ctx_mode`、`outline_syncing: bool`
  - `render()` 里中间区按 `editor_view` 分派；`set_preview_visible` 纳入 `editor_view` 条件
  - `import_markdown_from` 改为写 `deck.outline` + 切视图；新增 `new_outline` / `outline_from_slides` / `apply_outline_dialog` / `apply_outline_sync`
  - `send_chat` 按 `chat_ctx_mode` 选上下文；新增 `extract_markdown_block` / `apply_pending_outline` / `render_outline_candidates`
- `docs/deck.schema.json` + `docs/deck-schema.md`：字段与方言语法
