# 新建 PPT 概要（创建 schema）计划

> 目标：现有「文件 → 导入 Markdown 大纲…」只能导入已有的 `.md`；本次新增**应用内创建 schema** 的入口：
> 点击「新建 PPT 概要」→ 左侧 Markdown 编辑器、右侧 AI 对话（AI 可辅助改概要）→ 生成 `.hppt.json` 工程。
> 相关代码：`gpui-demo/src/main.rs`、`gpui-demo/src/model.rs`。

## 已确认的决策

| 项 | 选择 |
| --- | --- |
| AI 改概要方式 | **整篇重写**：AI 回复里给 ` ```markdown ` 块，整体替换编辑器内容；保留「撤销 AI 改动」 |
| 生成后概要处置 | 存为同名 `.md`（`decks/<名字>.md`）+ 工程 `decks/<名字>.hppt.json`，切回编辑视图 |
| 入口 | 文件菜单新增「新建 PPT 概要…」，快捷键 ⌘⇧N；保留现有「新建文稿」「导入 Markdown 大纲…」 |

## 1. model.rs：概要模板与统计

- `outline_template() -> &'static str`：3 页骨架（`# 演示标题` + 两个 `##` 与要点），进入概要模式时预填。
- `outline_heading_count(&str) -> usize`：页数统计，规则与 `slides_from_markdown` 同一套
  （`# / ## / ###` 且后跟一个空格）。
- 新增单测；**不改** schema / `validate()` / 现有 `slides_from_markdown`。

## 2. main.rs：状态与入口

- `actions!` 增加 `NewOutline`、`GenerateDeck`；键位 `cmd-shift-n`、`cmd-enter`。
- 文件菜单在「新建文稿」后新增「新建 PPT 概要…」。
- 新字段：
  - `outline_mode: bool`
  - `outline_input: Entity<TextareaState>`（等宽 Markdown 编辑器；`InputEvent::Change` 只写内存，不触发预览）
  - `outline_msgs: Vec<ChatMsg>`（概要对话与工程改稿对话分开，避免 ops 协议与 markdown 协议互相干扰）
  - `outline_undo: Vec<String>`（AI 整篇重写前压一份快照）
  - `outline_path: Option<PathBuf>`（从 `.md` 导入时确定的路径）
- `new_outline()`：载入模板、清空 outline 对话、复位 undo 栈、标脏。
- 快捷键对话框补一行「⌘⇧N  新建 PPT 概要」。

## 3. 界面：`render_outline_mode()`

```
┌ 顶部菜单栏（沿用 render_menubar）──────────────────────────────┐
│ 概要 │ 导入 .md… / 生成演示 / 撤销 AI 改动 │      │  AI Chat     │
│ ─────────────────────────────────────────────  │  消息列表      │
│  Textarea（等宽、撑满高度、可滚动）              │  输入框        │
└ 状态栏：概要模式 · N 页 · 未保存 ──────────────────────────────┘
```

- `render()` 在 `outline_mode` 下走 `render_outline_mode()`；`h_resizable` 左面板可伸缩（默认约 60%），
  右面板固定 `300px` 复用 `render_chat`。
- 概要模式下不渲染预览 WebView，统一走 `set_preview_visible(false)`（复用「菜单/弹窗遮挡」那套开关，
  避免原生子视图盖住 GPUI 内容）。
- `render_chat` 增加 outline 分支：上下文行显示「概要：N 页」，而不是「Schema vX + N 页 / M 元素」。

## 4. AI 概要对话（整篇重写）

- `OUTLINE_GUIDE: &str` 协议说明：只回 ` ```markdown ` 代码块（完整改写后的概要）；
  每个 `#/##/###` 标题为一页，其后文字为正文；不需要改概要时不要给代码块。
- `send_chat()` 在 `outline_mode` 下改走 outline 分支：
  - `context = OUTLINE_GUIDE + 【当前 PPT 概要（Markdown）】\n<编辑器内容>`
  - 历史取 `outline_msgs`；仍用 `call_model()`（OpenAI 兼容，`cx.background_spawn`）。
  - 回复交给 `apply_outline_reply()`：取 ` ```markdown ` 块 → 当前内容压入 `outline_undo` →
    `outline_input.set_value()` 整体替换 → 追加 `ChatRole::Notice`（`AI 已更新概要：N 页`）；
    没有代码块就只追加 assistant 文本。
- 未配置大模型 / 调用失败的分支沿用现有文案。

## 5. `generate_deck_from_outline()`（生成 schema）

1. `slides = model::slides_from_markdown(&md)`；为空 → 只提示「没找到标题（需要 # / ## / ### 开头）」。
2. `Deck { meta.title = 首个标题(去 #), slides, .. }`，跑 `model::validate`；失败则提示并留在概要模式。
3. 落盘：`decks/<名字>.md`（概要原文）+ `decks/<名字>.hppt.json`（工程），`deck_path` 指向后者，`dirty = true`。
4. 退出概要模式 → `sync_all_inputs` → `push_preview` → 状态栏「已生成 N 页演示 · decks/<名>.hppt.json」。
5. 「返回编辑器」不落盘，直接退出概要模式（内容留在 `outline_input`）。

## 6. 文档与验证

- `gpui-demo/README.md`：新增「新建 PPT 概要（创建 schema）」小节（入口、界面、AI 协议、落盘路径、快捷键）。
- `cargo test` 跑新增单测。
- 手动验证：⌘⇧N → 见模板 → 右侧让 AI 扩写 → 编辑器被整篇替换且可撤销 → 生成演示 → 回到编辑视图预览正常；
  可选 driver（`GPUI_KIT_DRIVER=socket:...`）自动化。

## 回滚

`outline_mode` 相关字段与函数全部为新增；移除菜单项与两个 Action 即可退回现状，不触碰既有 schema 与导出链路。

## 文件清单

| 文件 | 改动 |
| --- | --- |
| `gpui-demo/src/model.rs` | 新增 `outline_template` / `outline_heading_count` + 单测 |
| `gpui-demo/src/main.rs` | 概要模式状态、入口、界面、AI outline 分支、生成 schema |
| `gpui-demo/README.md` | 新功能说明 |
