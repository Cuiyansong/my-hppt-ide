# 设计：三阶段流程（概要 → schema 拖拽编辑 → 预览导出）

**结论先行**

> 实施清单（可勾选）：`design/plan/three-stage-flow-tasks.md`（T0.1–T4.5，26 项，按 P0–P4 分组，每期有门禁）。
> 实施状态：**已完成**（2026-12-30，26/26；`cargo test` 25 项、`python3 bench/check_flow.py` 24/24）。

1. 把现在的「概要模式 / 编辑视图 / 预览模式」三个**彼此独立的界面分支**收敛成一条**三阶段流水线**，
   状态只有一个枚举 `App::stage: Stage { Outline, Schema, Output }`（取代 `outline_mode` + `preview_mode` 两个 bool）。
2. 三阶段共用**一个外壳**：菜单栏 + 阶段条（Stepper）+ Body + 状态栏。现在 `render_outline_mode` /
   `render_preview_mode` 各自整页重造一套菜单、状态栏，是「入口散、行为不一致、WebView 显隐出错」的根因。
3. **产物链即流程**：每个阶段有且只有一个「主产物 + 一个主按钮」：

   ```
   ① 概要                 ② 工程（schema）              ③ 输出
   outline 文本  ──生成──▶ deck.hppt.json   ──导出──▶ deck.html
   （人写 / AI 改）        （拖拽 / 属性 / AI ops）       （只读放映件）
        ▲                        │
        └──── 回读（显式点按钮）─┘
   ```

   `schema` 是唯一的完整真相（能 100% 还原任何状态）；`概要` 是内容层真相（只有页与文字，无坐标样式）；
   `html` 是单向输出，**永不回读**。
4. **WebView 显隐单点化**：只留 `sync_webview()` 一个函数，`want = stage == Schema && !menu_open && !dialog_open`。
   现在散落在 `new_outline` / `set_menu_open` / `set_dialog_open` / `enter_preview` / `leave_outline_mode` /
   `generate_deck_from_outline` 六处直接调 `set_preview_visible`，刚修的「菜单关闭把 WebView 又显示出来」就是它引起的。
5. 与既有设计 `outline-editor-design.md`（已确认 Q1–Q3）对齐：概要是**显式同步**，不后台偷改幻灯片；
   AI 改概要也是**先预览后应用**。三阶段流程正是这套模型的界面表达：① = 大纲编辑/润色，② = 画布，
   ③ = 输出；「应用为幻灯片」就是 ①→② 的那一步。

---

## 1. 现状盘点（要解决什么）

| 现状 | 问题 |
| --- | --- |
| `outline_mode: bool` + `preview_mode: bool` 两个正交 bool，`render()` 里 `if outline {…} if preview {…}` | 语义上是「三选一」，却允许 `outline=true && preview=true` 这种非法组合；每加一个模式就多一个 bool、多一处 `if` |
| `render_outline_mode` / `render_preview_mode` 各画一套菜单栏、状态栏 | 菜单项在三个分支里要各挂一遍（现在 outline 分支只挂了一半 Action）；标题、状态栏文案容易对不上 |
| `set_preview_visible` 被 6 处直接调用，各自判定「好像该不该显示」 | 刚修过的 bug：菜单关闭 → `set_preview_visible(true)` → 概要被 WebView 盖住 |
| 菜单「文件」里 13 项平铺（新建文稿 / 新建 PPT 概要 / 打开 / 保存 / 新建页 / 删除页 / 上下页 / 导入 md / 导出 html） | 三阶段的主动作都埋在菜单里；菜单项与阶段无关也无法置灰（`新建页` 在概要阶段点不动但没理由） |
| 「放映界面」六项设置（chrome）挂在 **编辑** 画布的工具栏里 | 它只影响 ③ 预览/导出，却出现在 ② 的一条工具栏上 |
| 底部 console（CSS/JS/类/选中元素）常驻 210px | ② 的画布被永久压掉 1/3；① / ③ 里它不相关 |
| `render_inspector`（文档/元素/放映三个页签）已是死代码 | 属性面板能力被压在 console 里，元素级属性没处放 |
| ① 的产物只有内存里的 `outline_input`，② 的产物是 `deck`，③ 的产物是 `last_export` | 三份产物没有统一的「保存/已保存/未保存」表达，状态栏只说 `dirty` |

---

## 2. 产物与文件（流程的数据基础）

| 阶段 | 产物 | 文件 | 谁写 | 能否手改 | 回读 |
| --- | --- | --- | --- | --- | --- |
| ① 概要 | outline 文本（Markdown） | `decks/<name>.md` + 工程内 `deck.outline`（真相） | 编辑器 / AI 整篇重写 / 导入 `.md` | 能 | ①→② 单向后丢失坐标样式 |
| ② 工程 | `Deck`（schema v0.1.0） | `decks/<name>.hppt.json` | 拖拽 / console / AI ops / 手改 JSON | 能 | 完整还原，唯一真相 |
| ③ 输出 | 单文件 HTML | `decks/<name>.html` | 导出（`render::export_html`） | 能改但**不回读** | 无 |

规则：

- **同名三件套**：`decks/<name>.md` / `decks/<name>.hppt.json` / `decks/<name>.html`。
  `<name>` 取概要第一个标题（`outline_slug`，非法字符换 `_`，空则 `outline`）。
- 任意阶段 `⌘S` = 保存**当前阶段产物**：① 写 `.md`，② 写 `.hppt.json`，③ 写 `.html`（= 导出）。
- 打开 `.hppt.json` 直接进 ②；打开 `.md` 进 ①；③ 只能从 ②/① 生成的工程进入。
- 只有 ② 的 `dirty` 影响窗口标题的「未保存」；①③ 用阶段条上的小圆点表达。

---

## 3. 状态机

```rust
#[derive(Clone, Copy, PartialEq)]
enum Stage { Outline, Schema, Output }
// App: stage: Stage（默认 Schema，兼容现有启动路径）
// 过渡期保留派生 getter：fn outline_mode(&self) -> bool { self.stage == Stage::Outline }
```

| 转换 | 触发 | 守卫 / 副作用 |
| --- | --- | --- |
| 任意 → ① | 阶段条点 ① / `⌘1` / 文件→新建 PPT 概要… | 进入前若 ② `dirty` 不阻塞（保持「不自动保存」文化），只把圆点留在 ② 上 |
| ① → ② | **`生成演示 ▶`（⌘↩ / ⌘2）** | 概要解析 0 页 → 状态栏告警、不跳；解析出页数 ≥1 → 生成 deck（`meta.title` = 首个标题）→ `validate` → 写 `.md` + `.hppt.json`；**若当前 deck 已有手工改动（`dirty` 或有 `outlineKey` 不匹配）→ 冲突弹窗「覆盖 / 另存为新工程 / 取消」** |
| ② → ① | 阶段条 ① / `⌘1` / 「回到概要」 | 回读顺序：`deck.outline`（若有）→ 同名 `.md`（若存在）→ `outline_from_deck(&deck)` 反推；回读**不动** slides；若两者不一致给提示「概要与当前幻灯片不同步，需点『生成演示』才会生效」 |
| ② → ③ | **`▶ 预览导出`（⌘3）** | 现有 `enter_preview()`；先 `push_preview` 保证最新 |
| ③ → ② | 「← 返回编辑」/ `Esc` / `⌘3` | 现有 `exit_preview()` |
| ① → ③ | 阶段条 ③ 置灰 | tooltip「先生成演示，再预览导出」 |
| ③ → ① | 需先 ③→② | 同上 |

未保存处理：不新增自动保存，也不阻塞切换；状态栏常显当前阶段与 `dirty`。

---

## 4. 统一外壳

```
┌───────────────────────────────────────────────────────────────────────────────────┐
│ 文件  视图  配置  帮助                                         deck.hppt.json ·未保存 │
├───────────────────────────────────────────────────────────────────────────────────┤
│  ① 概要 ──── ② 工程 ──── ③ 预览导出                        [ 本阶段主按钮 ]         │  ← 阶段条
├───────────────────────────────────────────────────────────────────────────────────┤
│                                                                                   │
│                                  Body（三选一）                                     │
│                                                                                   │
├───────────────────────────────────────────────────────────────────────────────────┤
│ 状态：<一句话提示>                          5 页 · 第 2 页 · 方案 light · v0.1.0…  │
└───────────────────────────────────────────────────────────────────────────────────┘
```

**阶段条**（`render_stage_bar`）一行三格，每格：序号圆点 + 阶段名 + 该阶段主产物文件名（灰字，未落盘显示「未保存」）。
当前阶段高亮；不可达（③ 无 schema）置灰 + tooltip。右侧固定放**本阶段唯一主按钮**：

| 阶段 | 主按钮 |
| --- | --- |
| ① | `生成演示 ▶`（⌘↩） |
| ② | `▶ 预览导出`（⌘3） |
| ③ | `导出 HTML…`（⌘E） |

这样三个阶段在同一个位置、同一套视觉下推进，「下一步是什么」永远可见。

---

## 5. 各阶段界面布局

### 5.1 ① 概要（内容层）

```
┌ 左：Markdown 概要（Textarea / Editor，可拖宽，默认 60%） ┬ 右：AI 改概要（320px） ┐
│ 条：导入 .md… │ 撤销 AI 改动 │ 从幻灯片生成概要            │ 上下文：概要 5 页       │
│                                                        │ 消息列表（可滚）        │
│ # 年度复盘                                              │  ┌ 差异预览 / 应用 / 放弃│
│ ## 关键结论                                             │ 快捷指令：润色 精简 扩写 │
│ - 收入 +18%                                             │ 拆页 合并 补备注        │
│                                                        │ [ 输入框 ]  [发送]      │
├ 概要体检：5 页 · 12 要点 · ⚠ 第 12 行「##」缺空格 ─────────┴─────────────────────────┤
```

- 左面板：`h_resizable`；② 的空态提示「先写 `## 标题`」。
- 「撤销 AI 改动」：沿用 `outline_undo` 栈。
- 概要体检：页数 / 要点数 / 解析告警（`parse_outline().warnings`），替代现在重复在顶部与状态栏显示的页数。
- AI 面板复用 `render_chat`，仅换标题、上下文行与协议（` ```markdown ` 整篇重写；按 `outline-editor-design.md` Q3 改为
  `pending_outline` + 差异预览 + 应用/放弃）。

### 5.2 ② 工程（schema 实时拖拽编辑）

```
┌ 幻灯片 220 ┬ 画布（WebView 编辑壳，实时拖拽/缩放/吸附） ────────┬ AI ops 300 ┐
│ 1 封面     │ 条：撤销 重做 │ 比例 ▾ │ 缩放 ▾ │ ＋元素 ▾ │ 页面 ▾ │ 上下文：deck │
│ 2 关键结论 │                                                │ 消息…          │
│ 3 …        │            （页内元素选中、拖动、改文字）            │ [输入框]       │
│            ├ 属性 / 控制台（可折叠，默认 200px） ───────────────┤               │
│            │ 选中 s1-x3 · text │ 文字 │ X Y W H │ CSS │ JS │ 类 │               │
└────────────┴────────────────────────────────────────────────┴───────────────┘
```

相对现状的**整理**（不是重写）：

- 「放映界面」六项（chrome）**搬到 ③**（它只影响预览/导出）；② 工具栏保留比例、缩放。
- 把 `文件` 菜单里的「新建页 / 删除页 / 上一页 / 下一页」在 ② 的工具条上「页面 ▾」下拉里有一份入口（菜单仍在）。
- console 与右 chat 面板**可折叠**（标题栏箭头），折叠后画布占满，给拖拽留出空间。
- 元素级属性继续走 console（`el_x/y/w/h`、文本、CSS/JS/类），本阶段不引入新的属性面板（`render_inspector` 的死代码可选清理，P4）。

### 5.3 ③ 预览导出（输出层）

```
┌ 条：← 返回编辑 │ 目标：decks/年度复盘.html │ 放映界面 ⚙ ▾ │ 导出 HTML…（⌘E） ┐
│                                                                          │
│                  WebView = 导出件本体（整幅，翻页/目录/主题/交互全在）        │
│                                                                          │
└ 状态栏：上次导出 /Users/…/decks/年度复盘.html                                ┘
```

- 现在的 `render_preview_mode` 顶条只有「退出预览」，把**导出、目标路径、chrome 设置**搬进来，这里就是「交付」的地方。
- `Esc` 退出（沿用 WebView 内 `exit-preview` IPC）。

---

## 6. WebView 可见性：单点

```rust
fn sync_webview(&mut self, cx: &mut Context<Self>) {
    let want = self.stage == Stage::Schema && !self.menu_open && !self.dialog_open;
    self.webview.update(cx, |v, _| if want { v.show() } else { v.hide() });
}
```

- 所有调用点（菜单/弹窗开关、阶段切换、进入/退出预览、生成演示、载入文件）只改 flag，然后 `sync_webview(cx)`。
- ② 的预览槽占位（`render_preview_slot` 里 `hidden` 时铺的占位层）改为 `stage != Schema || menu/dialog`。
- 回归断言：三阶段各切一次 + 菜单开关一次，`WebView::visible()` 必须与 `want` 一致（见 §9）。

---

## 7. 菜单与快捷键收敛

| 位置 | 内容 |
| --- | --- |
| 文件 | 新建 PPT 概要…（⌘⇧N，→ ①）· 新建文稿（⌘N）· 打开…（⌘O）· 保存（⌘S）· 另存为…（⇧⌘S）· 导入 Markdown 大纲…（→ ①）· 导出 HTML…（⌘E，→ ③） |
| 视图 | 阶段：① 概要 ⌘1 / ② 工程 ⌘2 / ③ 预览 ⌘3 · 比例 16:9 / 4:3 · 缩放 适应/100%/150% · 方案列表 · 主题 明/暗 |
| 文件（页面项移入「页面」或保留） | 新建页（⌘M）· 删除页 · 上一页（⌥⌘←）· 下一页（⌥⌘→）——**仅在 ② 可用**，其余阶段 disabled |

实现上菜单项 `disabled` 现有 `menu_with_disabled(…, cond)` 已支持，条件里加 `stage != Stage::Schema`。
阶段切换用 `actions!` 里新增 `StageOutline / StageSchema / StagePreview`（`⌘1/⌘2/⌘3`），菜单与阶段条共用同一 Action。

---

## 8. 已确认决策

| # | 决策 | 选定 | 含义 |
| --- | --- | --- | --- |
| Q1 | 外壳形态 | **单窗口 + 阶段条** | 一套菜单栏 + 阶段条 + Body + 状态栏；三阶段在同一窗口内切换，入口/状态栏/WebView 显隐各只有一处 |
| Q2 | 概要的真相 | **`deck.outline` 字段** | 概要随工程一起存（`serde(default)` + `skip_serializing_if`，旧文件兼容）；`.md` 只当导入/导出载体；与 `outline-editor-design.md` 一致 |
| Q3 | 项目文件布局 | **同名三件套平铺** | `decks/<name>.md` + `decks/<name>.hppt.json` + `decks/<name>.html`，兼容现有 `decks/deck.hppt.json` |

由此确定的两条实现约束：

- `deck.outline` 为内容层唯一真相；`.md` 仅在「导入 .md」「生成演示」「导出概览」时读写，**不**作为运行期真相。
- `generate_deck_from_outline` 的覆盖判定改成对比 `deck.outline` 与编辑器文本（不再依赖外部文件是否存在）。

---

## 9. 分阶段实施计划

| 期 | 内容 | 文件 | 验收（driver / 单测） |
| --- | --- | --- | --- |
| **P0 外壳** | `Stage` 枚举替换 `outline_mode`/`preview_mode`；`render()` 统一为 菜单栏 + `render_stage_bar` + Body + 状态栏；`sync_webview()` 单点；`render_outline_mode` / `render_preview_mode` 去掉各自的菜单与状态栏 | `main.rs` | 三个阶段的 driver 截图与今天行为一致；`find role:button` 在 ① / ③ 能看到菜单栏按钮；菜单→①→生成→②→③→② 全链路无 WebView 遮挡 |
| **P1 阶段①** | 本阶段主按钮与守卫（0 页不放行）；概要体检行；②→① 回读（`deck.outline` → 同名 md → `outline_from_deck`）；覆盖冲突弹窗；`⌘1/2/3` | `main.rs`（`model.rs` 加 `outline_from_deck`） | 单测 `outline_from_deck` 往返；driver：空概要点「生成演示」留在 ①；已有 deck 时弹冲突框 |
| **P2 阶段②** | chrome 设置搬到 ③；② 工具栏加「页面 ▾ / ＋元素 ▾ / 比例 ▾ / 缩放 ▾」；console 与 chat 可折叠；页面类菜单项按阶段 disabled | `main.rs` | driver：折叠后画布高度变化；chrome 按钮只在 ③ 出现 |
| **P3 阶段③** | 顶条加导出按钮 / 目标路径 / chrome 设置；`⌘S` 在 ③ = 导出；导出后状态栏给路径 | `main.rs`、`store.rs` | driver：③ 点导出 → 文件存在且大小 >0 |
| **P4 文档** | `gpui-demo/README.md` 加「三阶段流程」章节（替换现在的三处零散描述）；清理 `render_inspector` 死代码（可留 `#[allow(dead_code)]` 注释说明）；`design/README.md` 索引 | `README.md` | 文档与 `find role:button` 实测一致 |

**回滚**：P0 是等价搬迁（行为不变），可单独 revert；P1–P3 只加按钮/卡片，不改 schema，逐期可回滚。

---

## 10. 风险与注意

- `Stage` 替换两个 bool 会牵到 40+ 处 `if self.preview_mode` / `if self.outline_mode` → 先只做「命名替换 + 派生 getter」，
  再逐处把「模式判断」改成「阶段判断」，避免一次大改。
- WebView 显隐归一处后，若某条路径忘了 `sync_webview`，最坏是黑一块（不致命）；用 driver 断言兜住。
- ① 的 `Textarea` 大文档性能（几千行）与 IME：P1 先保持 `Textarea`，如卡再换 `Editor`（`outline-editor-design.md` §5.2）。
- ①↔② 的「不同步」状态必须显式可见（阶段条上的小圆点 + 状态栏提示），否则用户会以为改了概要就生效。

---

## 相关

- `design/designs/outline-editor-design.md` — 概要的数据模型（`deck.outline`）、同步计划、AI 预览后应用（Q1–Q3 已确认）
- `design/requirements/outline-mode-plan.md` — 本次已实现的「概要模式」最小版本（本文档是它的流程化重构）
