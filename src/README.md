# my-hppt-ide（gpui-demo）

基于 [GPUI Kit](https://gpui-kit.com/zh-CN/docs/) 的 macOS 桌面端 HTML 幻灯片 IDE。

**当前进度：Phase 1 数据闭环 + Phase 2 页内动态编辑 + 放映 chrome（S1）+ 过渡与步骤（S2）+ 自动播放（S3）+ 双主题（S4）+ 交互控件（S5）+ 编辑器 UI（S6）+ 表格与主题变量（S7）**

```
┌────────────┬──────────────────────────┬─────────────┐
│ 幻灯片 · 5  │  预览（WebView 实渲染）    │  属性        │
│ 1. xxx     │                          │  标题 [ ]    │
│ 2. xxx     │   ← 与导出共用同一渲染器     │  正文 [ ]    │
│ …          │                          │  备注 [ ]    │
│ 新建/删除   │                          │  版式 3 选 1 │
│ 保存/导出   │                          │  元素 +文本/+矩形│
│            ├──────────────────────────┤             │
│            │  样式 / 脚本 控制台        │             │
│            │  CSS [        ] 应用 CSS  │             │
│            │  JS  [        ] 运行 JS   │             │
├────────────┴──────────────────────────┴─────────────┤
│ 状态提示                          5 页 · 第 2 页 · 未保存 │
└──────────────────────────────────────────────────────┘
```

## 运行

```bash
cd gpui-demo
export PATH="$HOME/.cargo/bin:$PATH"     # Homebrew 的 cargo 会用错工具链

cargo run                                # 打开 decks/deck.hppt.json（没有就新建 3 页）
cargo run -- /path/to/我的演示.hppt.json   # 直接打开指定工程文件
cargo run -- /path/to/目录/               # 打开 <目录>/deck.hppt.json
cargo run -- --help                      # 用法
```

界面里也能**打开**：左侧「打开…」按钮走系统文件选择器（只显示 `*.hppt.json`）。
保存与导出**跟着当前文件走**：保存写回打开的那个文件，导出默认写到同目录 `<名字>.html`
（`我的演示.hppt.json` → `我的演示.html`）。窗口标题显示当前文件名。

### 顶部菜单栏

```
┌──────────────────────────────────────────────────────────────────┐
│ 文件  视图  配置                                                      │
├──────────────────────────────────────────────────────────────────┤
│ ① 概要 ── ② 工程 ── ③ 预览导出                    [ 本阶段主按钮 ] │ ← 阶段条
├──────────────────────────────────────────────────────────────────┤
│ Body：① 左 Markdown 编辑器 + 右 AI 改概要                         │
│       ② 幻灯片列表 + 画布（拖拽）+ 属性/控制台 + AI Chat           │
│       ③ WebView 放映（导出件本体）                                 │
├──────────────────────────────────────────────────────────────────┤
│ 状态栏：<一句话提示>                        阶段 · 页数 · 方案 · v… │
└──────────────────────────────────────────────────────────────────┘
```

三个阶段共用一套外壳（菜单栏 + 阶段条 + Body + 状态栏），详见下面的「三阶段流程」。

| 菜单 | 项（括号里是快捷键，绑定 Action 后自动显示） |
| --- | --- |
| **文件** | 新建文稿 ⌘N · 新建 PPT 概要… ⌘⇧N · 打开… ⌘O · ─── · 保存 ⌘S · 另存为… ⇧⌘S · ─── · 新建页 ⌘M · 删除页 · ─── · 上一页 ⌥⌘← · 下一页 ⌥⌘→ · ─── · 导入 Markdown 大纲… · ─── · 导出 HTML… ⌘E |
| **视图** | ① 概要 ⌘1 · ② 工程 ⌘2 · ③ 预览导出 ⌘3 · ─── · 预览放映（导出效果）⌘⇧P · ─── · 画布 16:9 / 4:3（仅 ② 可用）· ─── · 适应窗口 / 100% / 150%（仅 ②）· ─── · 外观方案（暗色/亮色/科技蓝白/科技深蓝） |
| **配置** | 大模型配置…（**多套配置档案**：接口地址 / **API Key 打码显示、不可复制** / 模型，可新建/删除/指定生效）· 提示词配置…（系统 / 概要 / 工程三段提示词，改的是**当前生效**那份）　—　都存 **工程目录**下的 `.hppt-ide/config.json` |

> **打开只接受 `*.hppt.json`**（导入只接受 `.md / .markdown / .txt`）。
> gpui 的 `PathPromptOptions` 只有 `files/directories/multiple/prompt`，没有扩展名过滤字段，
> 所以系统面板里别的文件不会变灰；我们**在选中后校验**，不符合就在状态栏给出提示并拒绝载入
> （`model::is_deck_file` / `model::is_markdown_file`，有单测覆盖大小写）。

右侧显示当前文件名，改动后追加 `· 未保存`。

**放映 chrome（进度条 / 圆点 / 页码 / 提示条）**：`CHROME_CSS` 只在导出件里用
（编辑模式的预览壳不带 chrome，见下）。

- 进度条 = **整宽轨道**（`--line`）+ 内部填充（`#progress i`，`--accent → --violet` 渐变，`transition: width .26s`）
  —— 参考样例只有填充段（第 1 页仅 4% = 51px），在深色顶边几乎看不见，所以加了轨道
- 圆点 7px（`--line` / `.done` `--hl-line` / `.on` `--accent` + `scale(1.25)`），可点击跳页
- 页码胶囊：`clamp(14px,2.4vw,26px)` 定位 + 等宽 12px
- 提示条：`opacity:0` + `.show`，**0.5s 显示 / 5.2s 淡出**

**编辑模式不显示 chrome**（无进度条 / 圆点 / 页码 / 目录按钮 / 提示条）：
`preview_shell()` 只输出画布 + 选中层 + `#toast`。想看放映效果用「预览」。

**预览模式**（预览面板顶部 `▶ 预览` 按钮，或 视图 → 预览放映（导出效果）⌘⇧P）：

- WebView 里装的是 **`render::export_document(&deck)` 输出的 HTML 本体** —— 与 ⌘E 导出件**逐字节相同**，
  所以 chrome、翻页、目录抽屉、主题切换、自动播放、过渡全部就是导出后的行为（`deck.chrome` 的开关也照旧生效）
- 占满窗口（只剩顶部一条 `← 退出预览` + 说明），从**当前页**开始（URL 带 `#n` 锚点）
- 返回：点 `← 退出预览` 或 ⌘⇧P；退出时把 `preview_shell` 重新装回 WebView，`ready` IPC 回来后会重推当前页
- 预览模式下 `push_preview` 直接短路（WebView 里没有 `window.__ide`，写了也是空转）

**踩过的坑**：加载都走「临时文件 + `file://`」。同一个路径只差 `#anchor` 时 WebKit 按**同文档片段导航**处理，
不会重新读文件 —— 于是第二次进预览会继续显示编辑壳。所以临时文件名带自增编号
（`hppt-ide-webview-{gen}.html`，`preview_gen` 每加载一次 +1）强制整页导航。

**概要 → 工程的首页 / 尾页约定**（对照 `bench/build/reference.hppt.json` 的 `s1` / `s25`）：

```
# Pi Agent 介绍            ← 第一页 `#` = 封面（主标题）
`技术分享 · 2026`          ← badge（accent 小字）
> 极简、可扩展的终端 AI 编程智能体   ← lead 副标题
- 技术分享 / - 大数据事业部 / - 2026-11-04   ← tag 行（0–3 条）

## 第一章：认识 Pi           ← `##` = 章节页（自动大号序号 01，+ 标题 + 导语 + tags）
> 这一章讲什么
- 终端原生

### Agent 循环              ← `###` = 章节下的独立 Slide（标题 h2 纯色 + 要点）
- 要点一

# THANKS                   ← 末页 = closing
> 感谢观看                  ← 副标（缺省「感谢观看」）
```

层级固定为：`#` 主标题（只用于首页/尾页）· `##` 章节页 · `###` 章节下的独立 Slide；`####`+ 是页内小节。
`outline_from_deck` 按同一层级写回（section 页 → `##`，普通页 → `###`），`outline_template()` 也是这套示范。

`model::slides_from_markdown_with(md, scheme_id)` 按这套写法生成 `layout:"title"` / `"closing"` 版式，
**所有数字都取当前主题的 `design.spec.pages`**（`margin` / `top` / badge·title·lead·tag·sub 的 size·weight·color·align·h·gap·max，
以及 `titleStyle`）：dark / light 边距 64，jbf-blue / jbf-dark 边距 60；
`titleStyle:"grad"` 的主题（dark / jbf-dark）封面与尾页标题挂内置渐变类 `h1-grad`，`solid` 的主题（light / jbf-blue）只挂 `h1`。
`h1-grad` 是 `model::builtin_styles()` 里的内置类（渐变端点 `--fg → --accent → --violet`，换方案自动变色），
deck / 方案仍可用同名 `styles["h1-grad"]` 覆盖（jbf-blue 就是把它覆盖成纯色的那条）。
`outline_from_deck` 按同一套写回；`outline_template()`、`OUTLINE_GUIDE`、`DEFAULT_OUTLINE_PROMPT` 都同步了这套约定。

**外观方案（theme.schemes）**：多套可切换的观感 —— 颜色 / 字体 / 附加变量 / **命名样式覆盖**，
全部输出成 `html[data-theme="<id>"] …`，切换复用 `data-theme` 链路（瞬时、不重排）。
内置 4 套：`dark` / `light` / **`jbf-blue`（科技蓝白，京北方规范：`#0A308F` 深蓝 + 微软雅黑 + 平面卡片 + 纯色标题）**
/ `jbf-dark`（科技深蓝），值全部在 **`src/assets/themes.all.json`**
（编译期 `include_str!` 嵌入，改完重新 `cargo build`）：`base.dark` / `base.light` 各是一套
「4 颜色 + 6 变量」的完整盘，`schemes` 是 `jbf-blue` / `jbf-dark`（只写要覆盖的键）。
key 清单定义在代码里（`THEME_COLOR_KEYS` = `bg/fg/accent/muted`，`THEME_VAR_KEYS` =
`card/line/hl-bg/hl-line/scrim/violet`），有单测保证 `base.*` 给全；deck 的
`theme.colors` / `theme.light` / `theme.vars` / `theme.schemes` 永远优先于 `base`。

每套主题还带一份 **`design`** 约束（`model::DesignSpec`）：设计原则 `principles`、配色原则
`color.{principles,usage,areaMax,chart}`、PPT 设计规范 `spec.{canvas,title,body,radius,shadow,spacing,avoid}`。
它**只做数据/文档**（不进渲染、不进 `validate`），导出时原样嵌成
`<script type="application/json" id="theme-design">`，写 PPT / 喂模型时直接读这一份。编辑器里点方案即切换并**写回 `theme.mode`**（标脏，存盘后保留）；
**编辑视图 / 预览 / 导出**都用这套方案；
放映 tab 还能复制/删除方案、切换标题样式预设（渐变/纯色/描边/色块 → 改 `styles["h1-grad"]`）。
导出壳 `T` 键在全部方案间循环。细节见 `docs/deck-schema.md` §8。

**CSS 兼容性**：`render::webkit_prefix_css()` 在输出时给所有生成的 CSS（BASE/CHROME/EXPORT/PREVIEW/EDIT、
每页 `.e-*`/`.c-*`/`:hover`/`.active`、`deck.css`）自动补 `-webkit-` 声明，标准写法保留在后。
声明级重写（跳过引号/括号内的 `;`、保留注释与 `@media`、幂等），属性表见 `docs/deck-schema.md`。
单测 `render::prefix_tests`（4 项）。

**侧栏列表**：条目**左对齐**（编号用小平号灰字 + 标题），标题**单行最多 10 个字**，
超出的部分用 `…` 顶掉最后一个字（`Slide::short_title_max(10)`：11 字 → 9 字 + `…`，
所以总数永远 ≤ 10；`data-title` / 无障碍标签仍保留完整标题）。

**页操作都在「文件」菜单里**（侧栏底部不再放按钮，列表区整块留给幻灯片列表）：

| 菜单项 | 快捷键 | 不可用条件 |
| --- | --- | --- |
| 新建页 | ⌘M | — （在当前页后插入） |
| 删除页 | — | 只有 1 页时置灰 |
| 上一页 | ⌥⌘← | 已是第 1 页时置灰 |
| 下一页 | ⌥⌘→ | 已是末页时置灰 |

**画布比例**（视图菜单，默认 **16:9 = 1280×720**；`4:3` = `1024×768`）：

切换时内容**等比缩到全部装得下**并居中（等同 PowerPoint 的「保证适合」，不做裁切）：
缩放系数 `k = min(newW/oldW, newH/oldH)`，frame 先 ×k 再平移 `(newW−oldW·k)/2`、`(newH−oldH·k)/2`；
字号/圆角/表格字号同乘 k 并夹到合法范围。16:9 → 4:3 时 k=0.8，内容 1024×576，**上下各留 96px** 画布背景。

**导出留边**：导出的 HTML 在任意比例浏览器里都按 `min(vw/W, vh/H)` 缩放并居中
（居中偏移取整到设备像素；1x 屏上只有 `k` 贴近整步、缩水 ≤ 8% 时才吸附到 0.5 步长，其余情况一律铺满窗口，见 `docs/deck-schema.md` §11），
`html,body{overflow:hidden}` 不留滚动条，剩余区域用投影的 `--bg` 填充（16:9 / 4:3 都一样）。
回归：`bench/check_letterbox.py` —— 16:9 与 4:3 各跑 6 种视口，验证缩放尺寸、居中、无滚动条、留边色 = `--bg`。

**预览缩放**（视图菜单）：`适应窗口` 把 1280×720 缩到面板里（默认，k≈0.5）；`100%` / `150%` 按绝对比例渲染。
排查细边框、细线、字距时用 100%：拟合视图下 1px / alpha .16 的边框会被压成亚像素（对比度约 18），
100% 下是 2 物理像素（对比度约 37），和导出文件一致。

放大后画面会超出面板，此时可以**平移**：

| 操作 | 行为 |
| --- | --- |
| 滚轮 / 双指滑动 | 上下、左右平移（内容小于视口时自动居中） |
| **中键**按住拖动 | 平移（deck 里有全画布背景形状时，“空白处”被它占着，所以给中键留了一条路） |
| 点选元素 | 自动把该元素**整块挪进视野**（比视口还大就居中） |
| 换缩放 / 切页 | 平移回到居中 |

选中、拖拽、缩放的坐标换算都 ÷ 当前缩放系数，所以放大后照样能拖（回归：`bench/check_edit.py` 6/6）。

快捷键通过 `cx.bind_keys` + `gpui::actions!` 实现，菜单项用 `PopupMenu::menu(label, action)` 绑同一个 Action，
所以**菜单提示和真实键位是同一份定义**，不会对不上。

`导入 Markdown 大纲…`：`#` / `##` / `###` 各起一页，其后文字当正文（`model::slides_from_markdown`，有单测）；
导入后路径变为 `<md 所在目录>/<md 名>.hppt.json`，此时是未保存状态。

### 三阶段流程（① 概要 → ② 工程 → ③ 预览导出）

产物链就是流程：每个阶段一个**主产物** + 一个**主按钮**（阶段条最右侧）。

```
① 概要  outline.md ──生成演示──▶ ② 工程 deck.hppt.json ──导出──▶ ③ 输出 deck.html
  (人写 / AI 改)                  (拖拽 / 属性 / AI ops)          (只读放映件)
        ▲                                  │
        └──────── 回读（显式点，不动 slides）─┘
```

| 阶段 | 主产物 | 主按钮 | 布局 |
| --- | --- | --- | --- |
| **① 概要**（⌘1 / 文件→新建 PPT 概要…⌘⇧N） | `decks/<名字>.md` + `deck.outline` | `生成演示 ▶ ⌘↩` | 左 Markdown 编辑器（可拖宽）+ 右「AI 辅助改概要」+ 底部体检行 |
| **② 工程**（⌘2，默认） | `decks/<名字>.hppt.json` | `预览导出 ▶ ⌘3` | 幻灯片列表 + 画布（WebView 实时拖拽）+ 属性/控制台 + AI Chat |
| **③ 预览导出**（⌘3） | `decks/<名字>.html` | `导出 HTML… ⌘E` | 顶条（返回编辑 / 目标文件 / 放映界面 ⚙）+ WebView |

**状态机**：`App::stage: Stage { Outline, Schema, Output }`（取代原来的 `outline_mode` / `preview_mode` 两个 bool）。
转换唯一入口 `set_stage()`；`⌘1/⌘2/⌘3`、阶段条三个格子、视图菜单三项都绑同一个 Action。

**WebView 显隐单点**：`sync_webview()` 是唯一入口，`want = stage != Outline && !menu_open && !dialog_open`。
（原生 WebView 是窗口子视图，会盖住 GPUI 内容；以前散在 6 处各算一遍，漏一处就被盖住。）

**阶段 ① 概要的要点**

- 进入方式：`⌘⇧N` / 文件→新建 PPT 概要…（预填 3 页模板，`model::outline_template()`）；
  `⌘1` / 阶段条 ①（**回读**：`deck.outline` → 同名 `.md` → `outline_from_deck(&deck)`，**不动 slides**）。
- 真相是 `deck.outline`（随工程保存/打开，空则不写进 JSON）；编辑器每帧比对写回（历史栈自带 300ms 合并）。
- 体检行：`概要体检：N 页 · M 要点` + 告警（`model::outline_stats`：`##标题` 缺空格、标题后没文字、没有标题页）
  + 「⚠ 概要与当前幻灯片不同步，点『生成演示』才会生效」（点它直接生成）/「✓ 与当前幻灯片一致」。
- **生成演示**（⌘↩ / 主按钮）：0 页不放行（按钮置灰 + tooltip）；`dirty` 且已有幻灯片时先弹
  **覆盖冲突弹窗**（取消 / 另存为新工程（文件名冲突自动加 `-2`、`-3`）/ 覆盖并生成）；
  通过后写 `<名字>.md` + `<名字>.hppt.json`（含 `outline` 字段）→ 切到 ② → `sync_all_inputs` + `push_preview`。
- **AI 协议是「整篇重写」**（`OUTLINE_GUIDE`）：系统消息 = 协议 + 当前概要全文；回复里带
  ` ```markdown ` 块就整体替换编辑器内容（替换前压 `outline_undo`，点「撤销 AI 改动」逐次回弹）；
  没有块只当问答；块里没有 `#/##/###` 标题会被拒。概要对话存 `outline_msgs`，与工程改稿对话（`chat_msgs`）分开。

**阶段 ② 工程的要点**

- 画布工具栏：`撤销 · 重做 ｜ 页面 ▾ ｜ ＋元素 ▾`（Actions 与菜单同一套）；比例 / 缩放仍在「视图」菜单里。
- 「属性 / 控制台」与「AI Chat」都可折叠（标题条箭头）；**「属性 / 控制台」默认折叠**（只留 36px 标题条，把画布让出来；`App::console_collapsed` 初始 `true`，点标题条展开），「AI Chat」默认展开；折叠/展开会换 `h_resizable` 的 id 重新初始化布局
  （`resizable_panel::size` 只在首次布局生效）。
- **AI Chat 面板宽度**：默认 **30% 窗口宽**，最大可拖到 **50%**（`App::chat_panel_width()`，`win_w` 每帧从
  `window.bounds()` 刷新，所以窗口变大时上限跟着变）；① 概要阶段右栏同一套规则。
- 文件菜单里的页面类项只在 ② 可用；视图菜单里的比例/缩放在非 ② 阶段置灰。

**阶段 ③ 预览导出的要点**

- 顶条：`← 返回编辑`、`目标：<html 路径>`（导出后跟着更新）、`放映界面 ⚙`（六项 chrome 只在这里）。
- `⌘S` 按阶段语义：① 存 `.md` / ② 存 `.hppt.json` / ③ 直接导出 `.html`（不弹对话框）。
- `Esc` / `⌘⇧P` / `⌘3` 都能退出预览。

**同名三件套**（`App::deck_siblings`）：命名顺序 = 显式导入过的 `.md` → `deck.outline` 第一个标题（`outline_slug`）→
当前工程文件名；所以直接打开 `decks/deck.hppt.json` 时就是 `deck.md` / `deck.hppt.json` / `deck.html`。

单测：`model::tests::{outline_template_is_valid_and_countable, outline_stats_counts_and_warns,
outline_from_deck_roundtrip, deck_outline_field_roundtrips_json}`、`ops_tests::outline_reply_replaces_whole_markdown`。

### 导出对话框

点工具栏「导出…」会弹出对话框（不再直接写盘）：

| 字段 | 说明 |
| --- | --- |
| 导出目录 | 默认=当前工程所在目录；可手输，也可点「浏览…」用系统选目录 |
| 文件名 | 默认=`<工程名>.html`；改名即另存为；**没写 `.html` 会自动补上** |
| 导出 / 取消 | 导出后状态栏显示完整路径；取消则什么都不写 |

> 弹窗期间会**先隐藏预览 WebView**：`gpui-pre` 后端下原生 WebView 是子视图，会盖住同矩形的 GPUI 内容
> （见 `design/requirements/assumption-validation.md` 的 A1 结论）。对话框关闭后自动恢复显示。
>
> **顶部下拉菜单（文件 / 视图 / 配置）同理**：展开时先把 WebView 藏起来，否则菜单右半边会被
> WebView 盖掉（只会看到左侧一截）。菜单的 `on_open_change` 回调 → `App::set_menu_open`；
> 显隐统一由 `App::sync_webview` 按「阶段不是 ① 概要 ∧ 没有菜单/弹窗盖在上面」决定
> （`stage` / `menu_open` / `dialog_open` 三个输入），所以「菜单项里弹对话框」这类嵌套也不会互相抢显示。

首次编译约 6–8 分钟（~400 crate）。窗口打开后：

1. 左栏点页切换、`新建` 在当前位置插入一页、`删除` 删当前页
2. 右栏改 **标题 / 正文 / 备注**，预览实时刷新（60ms 防抖）
3. 右栏 **版式**：标题页 / 内容页 / 结束页（保留文本重建元素）
4. 左栏 **保存** → `decks/deck.hppt.json`；**导出** → `decks/export.html`

**导出物是一个完全自包含的单文件 HTML**：双击用浏览器打开即可放映 ——
`→ / 空格 / 点击` 下一页，`←` 上一页，`Home / End` 首末页，`F` 全屏，`⌘P` 每页一张打印（PDF）。

> `decks/` 是运行时生成的数据（已 gitignore）。删掉它再启动会回到默认的 3 页示例。

## 代码结构

| 文件 | 职责 | 行数 |
| --- | --- | --- |
| `src/model.rs` | JSON 模型（Deck / Slide / Element）、3 种版式生成器、`add_text`/`add_shape`/`add_image`、`validate()` | 475 |
| `src/image.rs` | 图片数据层：魔数嗅探、原始像素解析、`import_image`（读进 `deck.assets`）、`prune_assets` | — |
| `src/render.rs` | JSON → 规范 HTML（类规则）；主题 CSS 变量；**预览壳 + 页内编辑层 JS（IPC / 拖拽 / 缩放 / 吸附参考线）**；单文件导出文档 | 574 |
| `src/store.rs` | `decks/deck.hppt.json` 与 `decks/export.html` 的读写 + 载入校验 | 53 |
| `src/main.rs` | 应用壳 + IPC 处理 + 选中元素面板（删除 / 层级）+ 样式脚本控制台 | 780 |

### 关键设计

- **JSON 是唯一真相**，预览和导出都由 `render.rs` 派生，所以「所见即所得」是构造保证的（实测导出与预览 0 像素差）。
- **主题走 CSS 变量**：模型里颜色可写 `#rrggbb` 或 `var(--accent)`，换主题只改 `theme.colors` 四个值。
- **元素几何一律 px 画布坐标**（1280×720 逻辑画布），缩放只在展示层做 `transform: scale(k)`。
- **校验前置**：`validate()` 检查 id 唯一、颜色合法、字号范围、对齐枚举，保存/导出前都跑一遍，坏数据不落盘。

## 页内动态编辑（Phase 2-α）

A1 验证的结论：`gpui-pre` 下 GPUI 原生覆盖层会被网页遮住，所以**选中框/把手必须画在网页里**。
因此预览页只 `with_html` 加载**一次**，之后所有更新都是 `evaluate_script` 倾量操作 DOM，不再整页重载。

### 页面里的命令层 `window.__ide`

| 方法 | 作用 |
| --- | --- |
| `apply(html, js, runJs)` | 全量同步：把当前页 HTML 换入 `#stage-host`；`runJs !== false` 时重跑工程脚本 |
| `select(id)` / `clearSelection()` | 选中框 + 8 个把手（坐标用 `offset*`，不受画布缩放影响），并**通过 IPC 回传 Rust** |
| `setCss(css)` | 替换 `<style id="user-css">`，即用户 CSS 层 |
| `runScript(code)` | `new Function(code)` 在页面里执行，异常/返回值回显到页面底部 toast |
| `info()` | 返回当前页元素清单（id / x / y / w / h / text），调试和自动化用 |
| `toast(msg, isErr)` | 页面底部提示 |

**双向链路**：
- Rust → 页面：`evaluate_script("window.__ide.apply(html, js, true)")`
- 页面 → Rust：`window.ipc.postMessage(JSON.stringify({type, …}))` → `wry` 的 `with_ipc_handler` 把消息塞进 `async-channel` → GPUI task 里 `on_ipc()` 处理（不用轮询）

| IPC 消息 | 触发 | Rust 侧动作 |
| --- | --- | --- |
| `{type:'ready'}` | 页面加载完 | 下发 CSS + 当前页（不再靠定时器兜底） |
| `{type:'select', id}` | 点选元素 | `selected` 更新 → 面板显示 id / 位置尺寸 / 类型 |
| `{type:'frame', id, x, y, w, h}` | 拖拽或缩把手松手 | 写回模型 → `apply(..., runJs=false)` 重建 DOM |
| `{type:'log', text}` | 脚本主动上报 | 写进状态栏 |

**拖拽 / 缩放**（页内做，屏幕像素除以画布缩放系数）：
- 按住元素拖动改位置；8 个把手改尺寸（最小 8px）
- 拖拽期间用 inline style 保流畅；松手把最终 frame 交给 Rust，模型更新后 `apply` 统一重建

**吸附参考线**：
- 吸附目标（每次按下时现算）：**画布**左/中/右、上/中/下 + **其它元素**的左/中/右、上/中/下（排除自己）
- 阈值 `SNAP_PX = 8` 屏幕像素，换算成画布单位 `8 / scale`（缩放到任何比例手感一致）
- 移动：候选边三条（`x`、`x+w/2`、`x+w`）× 目标，取最近且在阈值内的，**按轴各吸一次**；
  缩放：只吸正在动的那条边（`w`→左、`e`→右、`n`→上、`s`→下）
- 参考线画在 `.guide-layer`（绝对定位、`pointer-events:none`），竖线/横线各 1px `#22d3ee`，
  带一个小标签写着吸到了谁（如 `s1-e1 左`）；松手即清空
- 参考线、把手都是**预览专用**，不进导出文件

**JS 持久化**：控制台「运行 JS」会把脚本存进 `deck.js`（随工程保存，导出时一并带上）；
每次 `apply` 后重跑一次，导出页在翻页脚本之前执行（带 try/catch）。输入框清空再点运行 = 清空脚本。

### 控制台怎么用

- **CSS** 例：`[data-id=s1-e1]{color:#f472b6;font-size:46px}` → 写进 `deck.css`，保存/导出都带上
- **JS** 例：`window.__ide.select('s1-x4')`、`document.querySelector('.slide').style.rotate='2deg'`、`document.querySelectorAll('.el').length`
- **元素 +文本 / +矩形**：往模型里加元素（带级联偏移）→ `apply` → DOM 里多一个 `<div class="el">`

### 元素级 CSS（`Element.style`）

`props` 只留内容与少数强类型字段（`text/size/weight/color/align`、`fill/radius`）；
其余外观走元素自己的 **`style` map：CSS 属性名 → CSS 值**（`border`、`padding`、`background`、
`border-radius`、`box-shadow`、`filter`… 共 81 个白名单属性，见 `model::STYLE_WHITELIST`）。

- 渲染上它追加在该元素类规则里 **props 之后**，所以能覆盖 `fill`/`radius`/`color`/`align`
- 几何/层级类属性（`left/top/width/height/position/transform/z-index`）**不在白名单** ——
  几何归 `frame`、旋转归 `frame.rot`、层级归 `elements` 数组顺序，避免两套真相抢
- `Shape.fill` 现在也接受 `linear-gradient()/radial-gradient()/conic-gradient()`
- 选中元素后，右上的「元素样式（CSS 属性名）」输入框直接写：
  `border:2px solid #38bdf8; padding:24px 32px; background:linear-gradient(135deg,#38bdf8,#818cf8)`
  写进白名单外的属性会在状态栏提示 `已忽略：left（不支持或由 frame 控制）`
- 值校验：非空、≤200 字符、无 `; { } < > \` 换行、无 `url(`/`expression(`/`javascript:`/`@import`

### 命名样式 / 类（`Deck.styles` + `Element.classes`）

复用样式：`deck.styles` 是「名字 → CSS 声明表」，元素用 `classes: ["card"]` 引用。

```jsonc
"styles": { "card": { "border": "2px solid #38bdf8", "padding": "24px 32px", "border-radius": "14px" } },
... "classes": ["card"]
```

- 渲染成 `.c-card{…}`，DOM 上是 `class="el el-text e-s1-x3 c-card"`
- **权重顺序**：`props` → 命名样式类（`.c-*`，按名字字典序）→ 元素 `style` → 用户全局 `css`
  —— 类能覆盖 `fill`/`radius`/`color`，元素 `style` 又一定压过类
- 类名规则 `^[a-z0-9][a-z0-9-]{0,31}$`；声明表共用同一份 79 项白名单
- UI：控制台「类名 + CSS + 保存为类」定义（CSS 留空再保存 = 删除该类并自动摘除）；选中元素后在「命名样式（类）」
  里空格分隔填类名，未定义的类会被拒并提示；控制台显示「已有样式类：…」

### 两个设计要点（踩过的坑）

1. **元素样式不进 inline style**。每个元素渲染成 `<style>.e-s1-e1{left:96px;…;font-size:64px;…}</style>` + `<div class="el el-text e-s1-e1" data-id="s1-e1">`。
   因为 inline style 会压过用户写的任何选择器（第一版就是这样，CSS 写了不生效）。改成类规则后，同等特异度时后写的用户 CSS 获胜。
2. **`<style id="user-css">` 必须在文档最后**。曾经放在 `<head>`，结果被 body 里的 per-element `<style>` 压住。
   现在预览里它在 `#stage-host` 之后，导出里它在 `.deck` 之后。

### 本阶段已知限制

| 限制 | 说明 |
| --- | --- |
| 脚本自激风险 | 持久化脚本若去改模型（发 `frame`），每次 apply 都会重跑它；已用 `apply(..., runJs=false)` 拆掉「脚本→模型→apply→再脚本」的环，但**写脚本时仍需幂等** |
| 旋转 / 多选 / 吸附未做 | 只支持单选 + 拖拽 + 8 把手缩放；对齐参考线、框选、旋转是下一步 |
| 数值输入未接 | 位置尺寸目前只能拖，不能在面板里直接输入（选中面板只读） |
| ~~选中不回传~~ ~~拖拽~~ ~~JS 不持久化~~ | ✅ 本轮已补（见上） |

## 文字排版约定

`.el-text` 的内容在 `frame` 框内**垂直居中**：

```css
.el-text{white-space:pre-wrap;line-height:1.2;
         display:flex;flex-direction:column;justify-content:center;}
```

原因：元素框高度通常按「多行文字 / 内边距 / pill 高度」给足（例如首屏 `badge` 框高 30px，
字号 12px × 行高 1.2 = 14.4px），不居中的话文字贴框顶，药丸/标签看起来明显上偏。
flex 居中后单行、多行、带 padding 的卡片内文字都自动居中；
`background-clip:text` 的渐变标题（`h1-grad`）照常工作。

验证：`hppt-export` 导出后截图像素量「框顶→文字顶」「文字底→框底」——
首屏 badge 从 2 / 17 变成 9 / 10，三个 tag 从 2 / 14 变成 7 / 9。

## 已知限制（留给后续 Phase）

| 限制 | 说明 |
| --- | --- |
| 源码视图未接 | A2 验证过「JSON ↔ HTML 双向可往返」，但要等后面加解析器 + 四条校验 |
| 只支持 text / shape | image / code / html 逃生舱在 Phase 3+ |
| 无文件对话框 | 目前固定读写 `decks/deck.hppt.json`，等接入 `prompt_for_paths` |
| 幻灯片列表不滚动 | 页数多会被裁掉，需要接 `Scrollable` |
| 单文件导出未处理字体 | 只用系统字体（A4 结论）；自定义字体需 base64/子集化 |
| 多选 / 旋转 / 撤销重做 | 下一步：框选多选、旋转把手、命令式撤销栈 |

## 放映 chrome（S1）

导出壳现在自带完整 chrome，开关走 `deck.chrome`（默认全开，`hint` 默认关）：

| 键 | 输出 | 行为 |
| --- | --- | --- |
| `progress` | `#progress` | 顶部 3px 进度条 |
| `dots` | `.dots i` | 底部圆点，`on/done` 两态，点击跳页 |
| `counter` | `#pg` | 右下角 `3 / 25` |
| `nav` | `[data-nav=prev|next]` | 翻页按钮，首末页禁用 |
| `outline` | `#outline-btn` + `#outline` | 目录抽屉，列出所有 `data-title`，当前页高亮，点击跳页 |
| `hint` | `.hint` | 左下角快捷键提示 |

快捷键：`→ ↓ Space PageDown` 下页 · `← ↑ PageUp` 上页 · `Home/End` · `O` 目录 · `Esc` 关目录 ·
`T` 切主题（需 `theme.light`）· `F` 全屏。点 chrome 元素不翻页。

页型：`slide.type`（`cover/section/toc/content/thanks`，留空由 `layout` 推导）→ `<section data-type>`；
`slide.name` → `data-title`（目录标题，留空取首个文本首行）。
主题：`theme.light` 写要覆盖的颜色即可，`T` 键 / 主题按钮在 `html[data-theme]` 上切换，写 `localStorage`。

**基准对比**：`bench/` 用参考样例（25 页）做对照，`python3 bench/compare.py` 输出 20 项行为对比，
当前 **20/20 一致** —— 见 [`bench/README.md`](../bench/README.md) 与 `bench/report.md`。

## 过渡与步骤（S2）

```jsonc
"transition": { "type": "slide-y", "distance": 14, "duration": 340, "easing": "ease", "directionAware": true }
```

| 字段 | 取值 | 说明 |
| --- | --- | --- |
| `slide.stepMode` | `none` \| `reveal` \| `focus` | reveal=逐个出现；focus=全部在场再轮流高亮 |
| `slide.spotlight` | bool | 有当前项时其余淡化到 .34 |
| `element.step` | 1..50 | 第 N 步出现（同号一起出现；0/缺省 = 一开始就在） |
| `element.focusable` | bool | 卡片/指标类，focus 模式候选 |
| `element.stepEffect` | `fade-up` \| `fade` \| `none` | 出现效果 |

前进/后退**先走步骤再翻页**；圆点、目录、`Home/End` 会重置目标页步骤；打印时强制展开全部步骤。
`python3 bench/check_steps.py` 跑 30 项 S2 断言（过渡参数、reveal/focus 步进、方向感 `from-top`、回退）。

## 自动播放（S3）

```jsonc
"autoplay": { "enabled": true, "autoStart": true, "autoStartDelay": 0.8,
              "defaultDuration": 2.0, "slideDelay": 1.5,
              "slides": { "s4": { "focus": true, "order": [2,1,3], "durations": [1.5,2.5,2.0] } } }
```

- `P` 键 / 播放按钮 开始暂停；按钮 ▶/⏸ + `.playing`
- 逐组 `reveal` 或 `focus` 轮播，每组停留 `durations[k]` / `defaultDuration`
- 步骤走完再等一个 `defaultDuration` → `slideDelay` → 翻页；末页自动停
- `apToken++` 令牌取消旧定时器；键盘翻页、点击、圆点/目录跳页都会打断播放
- `python3 bench/check_autoplay.py` 跑 20 项 S3 断言（含暂停冻结、恢复、手动打断、圆点跳页）

## 主题（S4）

```jsonc
"theme": { "mode": "dark", "remember": true,
           "colors": { "bg": "#05080f", … }, "light": { "bg": "#f5f8fd", … } }
```

- `mode` 写进 `<html data-theme>`；`remember` 决定是否用 `localStorage['hppt-theme']` 记住切换
- **首屏防闪**：`<head>` 里 `<style>` 之后一段内联脚本先定 `data-theme`，早于首次绘制
- `T` 键 / `☀☾` 按钮切换；chrome 颜色变量（`--chrome-*`、`--dot`、`--hint`）跟随 light 自动换一套
- `python3 bench/check_theme.py` 跑 17 项 S4 断言（mode 生效、记忆/不记忆、重新打开后的主题、防闪脚本位置）

## 交互控件（S5）

```jsonc
"elements": [
  { "id": "s1-c1-bg", "action": { "type": "focus" }, "focusGroup": "g1" },   // 点击聚焦（同组一起高亮/淡化）
  { "id": "s2-e1", "action": { "type": "goto", "slide": "s3" } },           // 跳页
  { "id": "s3-trig", "foldable": { "targets": ["s3-x1","s3-x2"], "expanded": false } },  // 折叠
  { "id": "s3-h1", "states": { "hover": {...}, "active": {...} }, "transition": { "duration": 220 } }
]
```

- `action`：`focus`（聚焦）/ `goto`（跳页）/ `toggle`（切换另一元素显隐）
- `focusGroup`：扁平模型里「一张卡片 = 底 + 文字」靠它成组（点任一成员一起高亮）
- `foldable`：点触发元素显示/隐藏 `targets`，文案在 `more`/`less` 间切换
- `states:hover/active` 输出 `.e-{id}:hover{…}` / `.e-{id}.active{…}`；`transition` 写进 `.e-{id}`
- 导出壳还支持**左 32% 点击回退**、**触摸滑动翻页**（≥56px）
- `python3 bench/check_s5.py` 跑 31 项断言（聚焦成组、聚光淡化、跳页、折叠、交互态、滑动、回退）

## 表格元素与主题变量（S7）

- `props.type = "table"`：`{ header, rows, size, stripe }` → 渲染 `el-table > table > thead/tbody`
- `theme.vars`：额外 CSS 变量（名字不带 `--`）→ `:root{--x:…}`；`theme.light.vars` 覆盖明暗两套
- 这两项是为「把参考样例 1:1 还原成 schema」而加的：见 [`bench/reference-schema.md`](../bench/reference-schema.md)

## WebView 重载与 IPC（`hppt://` 自定义协议）

**别把页面写进临时文件再 `file://` 加载** —— 那会让 wry 的 IPC 静默失效：

wry 0.57 在 macOS 上把「页面 URL」当作 IPC `Request` 的 URI，而 `http::Uri` 解析
`file:///…` 会失败（`invalid format`）→ `Request::builder().uri()` 出错 → `ipc_handler`
**一次都不会被调到**。页面照样能渲染、`window.__ide` 也还在，但 `select` / `frame`
消息全丢 —— 表现就是「③ 预览回到 ② 工程后，图片和卡片都拖不动、改不了大小」。
（`with_html` 首屏是 `about:blank`，`http::Uri` 认，所以启动时是好的，问题只在重载后暴露。）

现在整套页面走**自定义协议**：

```rust
.with_custom_protocol("hppt".into(), move |_id, _req| { /* 从 App::shell_slot 取 HTML */ })
// 重载：doc_url_for(n, anchor) → "hppt://app/doc/2.html"（合法 URI，IPC 正常）
```

- 内容放在 `App::shell_slot: Arc<Mutex<String>>`，协议处理器直接取（不再写临时文件）。
- 路径带自增编号 `n`：同一个 URL 只差 `#anchor` 时 WebKit 会当成「同文档片段导航」而不重载。
- 单测 `ops_tests::reload_url_must_be_ipc_compatible` 两头守着：新 URL 必须被 `http::Uri` 接受，
  同时 `file://` 必须仍被拒（避免这个坑悄悄回来）。

## 图片元素（`type: "image"` + `deck.assets`）

- **工程仍是单文件**：图片字节以 `data:image/<mime>;base64,…` 直接存在 `deck.hppt.json` 的顶层
  `assets` 表里（键 = 内容 sha256 前 16 位 hex），元素只写 `"src": "asset:<hash16>"`。
  所以搬移/发送/提 PR 只要拿 `.hppt.json`，**不会丢图**；导出天然是单文件。
- 元素：`{ type:"image", src, alt, fit, radius, pos, nat }` → 渲染 `.el.el-image > img`（`object-fit` 走 `--img-fit`）。
  几何仍是 `frame` → **拖动/缩放/旋转/吸附/步骤/折叠/点击行为全部复用**。
- 插入：画布工具栏 `＋元素 ▾ → 图片…`、下方面板「加元素 → 图片」、菜单「文件 → 插入图片…」（`⌘⇧I`）；
  原生文件选择器支持**多选**；扩展名与魔数**双校验**（拒「改名成 .png 的 SVG/HTML」），SVG 拒 `<script>` / `<!ENTITY`。
- 大小 / 位置：角柄对图片**默认等比**（按住 Shift 放开），边柄自由；下方面板 `X/Y/W/H` 可用，
  图片默认**锁定比例**（改 `W` 自动改 `H`）；另有「适应/填充/拉伸」「适应画布」「填充画布」「还原比例」。
- 限额：单张原图 5 MB、单页内联 12 MB、`assets` ≤ 64 条。超限：导入直接拒；渲染成虚线占位框 + 状态栏警告。
- 安全：**静态图一律 `<img>`**（`<img>` 里的 SVG 不跑脚本、不加载外链）；**动画 SVG（SMIL）是唯一例外**——
  先清洗（拒 `<script>` / `<foreignObject>` / `<style>` / `on*=` / `javascript:` / 外链）再内联成 `<svg>`，
  并给内部 `id` 加 `e-{元素id}-` 前缀、按 `fit` 写 `preserveAspectRatio`。**为什么必须内联**：
  WebKit 在「URL 加载的文档」里不播 `<img>` 里的 SMIL —— ② 工程（`with_html`/about:blank）能动、③ 预览不动，
  就是这件事；内联后两端都动（`check_image.py` 有断言，`bench/checks/check_image.py` 的动画 SVG 那 7 项）；
  `src` 只允许 `asset:<16hex>` 或 `data:image/<白名单mime>;base64,…`（路径 / `http(s)` / `file:` / `javascript:` 全拒）。
- **喂大模型时整张 `assets` 表被结构性剔除**（`build_chat_context` 不遍历它），上下文里只有
  `asset:9f2c1a4b… png 1600×900 2.4 MB` 这种短标签；`build_messages` 还带一道「出现 `base64,` 就丢段」的兜底自检。
- ops：`set_element` 的 `src` / `add_element type=image` 的 `src` **只能引用 `assets` 里已有的 hash**
  —— AI 只能把已有图片挂到别的元素上，**不能凭空造图**、也不能写 base64。
- 保存时 `image::prune_assets()` 清掉未被引用的条目（改图/删元素后不留死重量）。
- 已知限制：GIF 动画不受 CSS 控制（reduced-motion 关不掉）；位图放大会糊；
  「概要 → 重新生成工程」会丢图片元素（字节仍在 `assets` 里）。
- 详细规范：[`docs/deck-schema.md`](../docs/deck-schema.md) §2.18；设计：[`design/designs/image-element-design.md`](../design/designs/image-element-design.md)。

## 右侧面板：AI Chat

右侧现在是 **AI Chat 对话面板**：标题栏（`AI Chat` + `清空`）、消息列表（可滚动，用户 / AI 两条气泡）、
底部输入框 + `发送`按钮（Enter 发送、Shift+Enter 不发送）。

- 状态：`App::chat_msgs: Vec<ChatMsg>`（`ChatRole::{User, Assistant}`）、`chat_input: Entity<InputState>`。
- 发送：`App::send_chat()` 追加用户消息 → `cx.background_spawn` 里调 `call_model()`（**OpenAI 兼容 `/chat/completions`**，
  用系统 `curl`，不引额外依赖；带整段对话上下文 + `system_prompt`）→ 回复追加成 AI 消息；失败时把错误原文显示成一条 AI 消息。
  没配 API Key / 模型名时会提示去「配置 → 大模型配置…」填。
- 配置：`store::AiStore { profiles: Vec<AiProfile { name, config: AiConfig }>, active }` —— **可以配多套，指定其中一个生效**；
  每套 `AiConfig { base_url, api_key, model, system_prompt, outline_prompt, deck_prompt }`。存工程目录下的 `.hppt-ide/config.json`（chmod 600）。
  旧格式（扁平单个 `AiConfig`）由 `parse_store()` 自动包成名叫「默认」的一条，不用手改文件；
  `AiStore::add_copy()`（复制当前）/ `remove()`（至少留一条）/ `set_active()` / `unique_name()`（`配置 2`、`配置 3`…）；
  `load_store_from(path)` / `save_store_to(&store, path)` 是给单测用的路径版 IO。
  （`store::load_config()` / `store::save_config()`，写盘后 chmod 600）；默认
  `base_url=http://coder.devops.northking.net/v1`、`model=deepseek-v4.1-flash-1017`、`api_key` 留空由用户自己填。
  接口地址若已经写成 `…/chat/completions` 就不会再重复拼。
- 原来的「文档 / 元素 / 放映」三个标签页（`render_inspector`）已从 UI 上移除，函数留在 `main.rs`（`#[allow(dead_code)]`
  并注明原因）；它们的职责已拆到三阶段：元素几何/文字在 ② 的「属性 / 控制台」，放映界面六项在 ③ 的 ⚙，版式/过渡/自动播放仍是 `App` 字段。
- 面板在两个模式下复用：工程模式（消息 = `chat_msgs`，**Schema + 全部 Slide 上下文始终自动注入**，
  面板上不再有「上下文」说明行与开关；回复里的 ` ```json {"ops":[…]} ` 直接改 deck）；
  概要模式（消息 = `outline_msgs`，同样不显示上下文说明行；回复里的 ` ```markdown ` 整篇替换概要）。
  两个模式的消息列表、清空按钮、上下文都各自独立。

**推荐提示词（点一下即发送）**：两个阶段的对话面板在输入框上方都有「可以试试」+ tag 行的推荐词，
点 tag = 把该文字写进输入框并立刻发送（等同用户自己输入），上一条还在等回复时不重复发、也不清空输入框。

| 阶段 | 推荐词（`OUTLINE_SUGGESTIONS` / `DECK_SUGGESTIONS`，各 5 条、互不重复） |
| --- | --- |
| ① 概要 | 优化和润色 · 补上首页和尾页 · 按章节拆成更多页 · 把标题改成结论句 · 压缩到 6 页以内 |
| ② 工程 | 整体美化排版 · 按主题规范统一配色与字号 · 调整留白和栅格 · 精简特效、突出结论 · 检查交互与步骤 |

实现：`send_chat` 拆成「读输入框 → 清空 → `send_chat_text`」，tag 的 `on_click` 先 `set_value` 再调 `send_chat`，
发送逻辑只有一份；单测 `ops_tests::chat_suggestions_are_stage_specific` 守着两份常量。

## 动效（光源斜扫 / `m-*` 内置类 / 四条闸门）

- **两级开关**：`deck.theme.motion`（默认 `true`，进 schema）+ 主题的 `design.spec.motion.enabled`（默认 `true`）；任一为 `false` 就不发任何动效 CSS。
- **默认开箱效果**：**只给首页（`data-type="cover"`）与尾页（`data-type="thanks"`）的标题**——`render::motion_css()` 按主题的封面标题样式分流：纯色主题（light / jbf-blue）给 `.c-h1` 盖 `currentColor + var(--accent)` 光带；渐变主题（dark / jbf-dark）给 `.c-h1-grad` 加 `background-size:250%` 让它**自己的渐变流动**（不重写背景图）。选择器带 `.slide.active[data-type="cover"]`，所以**别的页与其它文字一律不动**，背景也没有光斑（`glow.target: "background"` 才是旧的整页光斑模式，内置主题都不用）。
- **内置类（统一 `m-` 前缀）**：`m-shimmer`（文字渐变流动，配 `h1-grad`）、`m-breathe`（呼吸）；与 `h1`–`h5`/`h1-grad` 同级，不用写进 `deck.styles`。
- **速度自适应**：主题给速度 `glow.speed`（dark 66 / light 60 / jbf-blue 56 / jbf-dark 66 px/s），导出时按封面标题框宽算 `--m-glow-dur = 宽 / speed`（clamp 5–40s）写进该元素规则 → 标题越宽越慢、横向速度恒定。
- **四条硬闸门**：`prefers-reduced-motion` / `@media print` / `.slide:not(.active)` 暂停（当前页的类是 `.active`，不是 `.on` —— 这条曾经写错导致"全页都不动"）/ `html.editing`（② 编辑壳带这个类，预览与导出不带）/ 手动 `html.no-anim`。
- **回归**：`bench/checks/check_motion.py`（17 项，含 `getAnimations()` 冻结两帧验证"在动"与"关得掉"）；单测 `motion_specs_present_and_dark_sweeps_left_to_right`、`motion_switch_defaults_on_and_can_be_turned_off`、`motion_css_emits_glow_classes_gates_and_respects_switch`。

## 多套大模型配置（配置 → 大模型配置…）

- 弹窗最上面是**配置档案**：一行按钮列出全部档案，**生效那条是高亮的**（`.primary()`），点别的就切过去；
  右侧 `＋ 新建（复制当前）`、`删除当前`（至少留一条，删掉生效那条会自动切到第一条）。
- 切换/新建/删除时**先把输入框里正在编辑的值收进原档案**（`ai_profile_apply()`），再回填新档案的值，
  API Key 仍只显示打码占位、不回显；每次操作都立刻 `save_store()` 落盘。
- 三个入口共用同一份「生效配置」：`send_chat` 用 `ai_store.active()` 发请求；`prompt_config_dialog` 改的也是生效那份；
  `清除已保存的 Key` 清的是生效那份。
- 落盘结构：
  ```jsonc
  { "active": "默认",
    "profiles": [ { "name": "默认", "base_url": "…", "api_key": "…", "model": "…",
                    "system_prompt": "…", "outline_prompt": "…", "deck_prompt": "…" },
                  { "name": "备用", "…": "…" } ] }
  ```
- 单测：`store::store_tests::{store_has_profiles_and_switches_active, store_parses_legacy_flat_config, store_saves_and_loads_via_config_path}`
  （切换/复制/删除/重名编号、旧扁平格式兼容、active 名字失效自动修正、落盘权限 600）。

## API Key 的显示与保护（配置 → 大模型配置…）

- **界面只显示打码串**：`store::mask_secret(key)` = 头 4 位 + 8 个 `*` + 尾 4 位（`sk-b********74f2`），
  长度 ≤8 的整串打码，空则显示「未设置」。打码串只出现在输入框的 **placeholder** 里
  （「已保存 sk-b********74f2 · 留空保持不变，粘贴新 Key 即覆盖」），弹窗上没有额外说明行。
- **真 Key 不进任何输入框**，所以选中/复制拿不到（输入框打开时是空的）。这是「不可复制」的实现方式，
  比 `InputState::masked(true)` 更彻底 —— 打码显示只是看不见，值仍在控件里就能被 `⌘A ⌘C` 复制出来。
- **留空保存 = 保持现有 Key**（绝不用界面上的掩码串覆盖真值）；**粘贴新 Key 保存 = 覆盖**。
- 「清除已保存的 Key」按钮：置 `pending_clear_key`，下一次 `render` 里清空并落盘
  （配置弹窗的 `on_click` 拿不到 `Window/Context`，和「覆盖并生成」用同一套 pending 手法）。
- 落盘是明文 `gpui-demo/.hppt-ide/config.json`（仍 chmod 600），只在发给模型接口时作 `Authorization: Bearer` 用。
  → 配置文件跟着工程目录走（可以进 git）；旧版本存过的 `~/.hppt-ide/config.json` 会在首次读取时**自动迁移**一份到工程目录。
- 单测：`ops_tests::mask_secret_hides_the_middle`（头尾保留 / 中间星号 / 短串全码 / 空 → 未设置）。

## AI Chat 面板（② 工程）交互细节

- **自动滚到底**：消息列表挂 `ScrollHandle`（`chat_scroll`），发消息 / 收到回复 / 出错都在同一个 update 里
  `scroll_to_bottom()`，不用手动拖滚动条。
  注意：列表滚动用 gpui 的 `overflow_y_scroll()` + 自己的 handle，滚动条是叠在上面的 `Scrollbar::vertical(&chat_scroll)`；
  **不能用 gpui-component 的 `overflow_y_scrollbar()`**——它内部 `Scrollable` 会另建一份 handle，
  外部的 `scroll_to_bottom()` 就不生效了（这条踩过坑）。
- **长回复**：AI 气泡最高 **300px**（`max_h(px(300.))`），超出后气泡内部自己滚动（每个气泡用独立 id 的
  `Scrollable`，否则同一调用点的多个气泡会共用一份滚动位置）。
- **可选中复制**：气泡正文用 `gpui_kit::base::SelectableText`（不再是 `Label`），根节点挂一层 `TextSelectionLayer`；
  拖动可选任意片段，⌘C 复制（已实测：选中 31–32 条那段，剪贴板里就是那段文字）。
- **回复状态提示**：发送后底部出现「AI 正在思考…」，回复到达后换成「✓ AI 已回复 · N 字」（`chat_busy` /
  `chat_reply_note`，发下一条时清空）；状态栏那份提示保留。
- **上下文 = 一个 Tag，只保留最新**：在预览里点选中框右上角小圆点加入上下文时，`keep_only_ctx()`
  **清空旧的全部**只留这一个（不再累积）；面板顶部显示 `上下文 [s1-e3 · text「…」]  ×`，
  点 `×`（`ctx-clear`）直接移除。发请求时它进 `build_chat_context` 的「用户点选加入的元素」段。
- 单测：`ops_tests::ctx_keeps_only_the_latest_element`（替换 / 重复加入 / 清空）。

## 配置文件在哪（工程目录，不是用户目录）

```rust
store::config_path()      // → gpui-demo/.hppt-ide/config.json
```

- 用 `CARGO_MANIFEST_DIR`（编译期工程目录）拼出来，**不受启动时 cwd 影响**；`$HPPT_CONFIG` 可以整体覆盖路径（测试/临时切换用）。
- 里面是 `AiConfig { base_url, api_key, model, system_prompt, outline_prompt, deck_prompt }`，写盘后 chmod 600。
- **一次性迁移**：如果工程目录里还没有配置、而 `~/.hppt-ide/config.json` 存在（旧版本存的），`load_config()` 会读旧的并把它写到工程目录，已有的 API Key / 提示词不丢。
- 单测：`ops_tests::config_lives_in_the_project_dir`（断言路径在工程目录下、不在用户目录）。

## 提示词设置（配置 → 提示词配置…）

`配置` 菜单分两个弹窗：**大模型配置…**（接口地址 / API Key / 模型，`ai_config_dialog`）
与 **提示词配置…**（`prompt_config_dialog`，Action `PromptConfig`）。

提示词弹窗里是**三段**多行输入框，每段各带一个「恢复默认」按钮；保存时只改这三段，
接口地址 / API Key / 模型原样保留（反过来在大模型配置里保存也只改那三项）。

| 字段 | 用在哪 | 拼在哪 | 默认值（`store::DEFAULT_*`） |
| --- | --- | --- | --- |
| `system_prompt` | 全局，两阶段都带 | `call_model` 里 system 消息开头 | `DEFAULT_SYSTEM_PROMPT`：「你是 my-hppt-ide（HTML 幻灯片编辑器）里的助手，回答尽量简短、可执行。」 |
| `outline_prompt` | ① 概要 | `build_outline_context`：主题约束 → `outline_prompt` → `OUTLINE_GUIDE` → 当前 Markdown | `DEFAULT_OUTLINE_PROMPT`：润色原则（改写口语化表达、每页 3–5 条要点、每条 ≤20 字、保持层级、不编造数据）+ **版式约定**（首页 `# 主标题` + `` `kicker` `` + `> 副标题` + `- 标签`；尾页 `# THANKS` + `> 感谢观看`；内容页 `##`）+ **主标题样式匹配**（`#` = 主标题，自动套主题 `titleStyle`：grad 文字渐变 / solid 纯色；内容页一律 `##`/`###` 纯色；除首页尾页外不用 `#`；概要里不写颜色/渐变/字号） |
| `deck_prompt` | ② 工程 | `build_chat_context`：**当前主题上下文**（`theme_chat_context`，第一段）→ 再 `deck_prompt` → 再压缩版 schema → 再全部 slides → 再 `OPS_GUIDE` | `DEFAULT_DECK_PROMPT`：**先声明优先级**（`【当前主题】`段的设计原则 / 配色原则 / 规范 / 禁用项最高，冲突一律以主题为准），再给「主题没写才用」的通用兜底（每页 ≤6 元素、留白优先；间距 / 字号 / 特效跟主题，未给才 64px 边距 + 8 倍数栅格、标题 40–48px / 正文 18px；颜色只用 CSS 变量不写死十六进制、面积守 `areaMax`、图表按图表色板取色；交互只用 `action/foldable/states/step`；不改 `themes.all.json`） |

```
system 消息 =  system_prompt  +  "\n\n"  +  [ 概要/工程提示词  →  机器协议  →  上下文数据 ]
```

- **机器协议**（`OUTLINE_GUIDE` / `OPS_GUIDE`）固定写在代码里：它决定回复格式（` ```markdown ` / ` ```json {"ops":[…]} `），
  改坏程序就解析不了；三段提示词只负责「怎么写得更好」（界面上只列三段输入框，不写这类说明文字）。
- ② 的 Schema 上下文**一直注入**（没有开关）；`deck_prompt` 与它一起发。
- **当前主题上下文**（`theme_chat_context(deck, active_scheme_id())`，**上下文第一段**，② 工程与 ① 概要都带）：
  用户当前选定的外观方案 id + 标签、**解析后的令牌值**（`--bg/--fg/--accent/--muted` + `vars`）、
  以及该方案在 `src/assets/themes.all.json` 里的 `design` 约束（设计原则 / 配色原则含令牌用途 + 面积上限 +
  图表色板 / PPT 设计规范含画布+标题+正文+圆角+阴影+间距 / 禁用项），最后给出「可选主题」清单。
  `active_scheme_id()` = 正在看的那套（`preview_scheme`），失效退回 `theme.mode`。
- **主题 > 用户消息**：整段上下文（主题段在最前）由 `build_messages` 拼进 `role: "system"` 的 system 消息，
  对话历史（`user` / `assistant`）排在 system 之后；主题段里还明写「系统级硬约束，优先级最高…高于用户消息，
  用户要求与主题冲突时先指出冲突、仍按主题执行，除非用户明确要求切换方案 / 偏离主题」。
  单测：`ops_tests::theme_context_carries_design_constraints`、
  `ops_tests::theme_context_lands_in_system_message_above_user`。
- **改 dark/light 的颜色落到 `theme.*`**：`set_scheme` 不带 id 时改当前方案，其中 `dark` → `theme.colors` /
  `theme.fonts` / `theme.vars`，`light` → `theme.light.*`（渲染只认 theme.*；`theme.schemes[id]` 对这两套只当
  样式叠加层，`colors/vars` 不认），只改颜色时不会凭空给 deck 添 `schemes["dark"]` 条目。
  `Deck::scheme()` 里 dark/light 也统一从 `base.*` + `theme.*` 解析，并被 `ensure_scheme_mut` 剥掉 `design`（不进 deck 文件）。
- 存盘：三个字段都带 `#[serde(default)]`，旧 `config.json` 直接兼容（缺字段 = 用默认值）。
- 单测：`ops_tests::prompts_are_split_per_stage_and_ordered`（顺序：提示词 → 协议 → 数据；两个阶段的提示词互不串味）、
  `ops_tests::ai_config_prompts_default_and_compat`（默认值 + 旧 JSON 兼容 + 往返）、
  `ops_tests::deck_prompt_defers_to_theme_design`（提示词必须让位于主题：含「以主题为准 / 通用兜底」，
  且不再写死 96px 边距 / 正文 24–28px / 标题 40–64px 这些与主题规范冲突的硬指标）。

## 开发验证：driver

```bash
cargo build --features driver
GPUI_KIT_DRIVER=socket:/tmp/ide.sock ./target/debug/gpui-kit-demo &
printf 'find role:button\nclick id:stage-primary\nscreenshot /tmp/x.png\nquit\n' | nc -U /tmp/ide.sock

python3 ../bench/check_flow.py     # 三阶段流程回归（24 项断言：阶段条/工具栏/产物/③ 顶条）
```

> driver 语法备忘：`click x y`（**不是** `x: y:`）；`key secondary-enter`；`wait 600`（毫秒）；`screenshot 路径`。
> `find` 只能看到**交互元素**（按钮/输入框/菜单项），纯 `Label` 静态文本不在无障碍树里 —— 需要被断言的
> 文字就要做成按钮（如 ① 的「概要体检」行）。
> `key` 组合键在无焦点时不会派发，脚本里验证快捷键请改用菜单项或按钮（同一套 Action）。

`find` 可以按 `label:`（按钮、输入框的 placeholder 都能定位），`click` / `type` / `key` / `drag` 驱动真实窗口。
只在 debug 构建且设了 `GPUI_KIT_DRIVER` 才启用，发布构建不会带上（除非显式开 `driver-in-release`）。

## 环境

| 项 | 要求 | 本机 |
| --- | --- | --- |
| macOS | 15+ | 14.6（实测可运行） |
| Rust | ≥ 1.100 | 1.101.0（`rust-toolchain.toml` 锁定） |
| Xcode CLT | 已安装 | ✅ |

依赖：`gpui-kit`（含 syntect）、`gpui-webview` + `wry`（预览）、`serde` + `serde_json`（工程文件）。

## 相关文档

### 需求与设计文档（`design/`）

- [`design/requirements/ppt-editor-feature-research.md`](../design/requirements/ppt-editor-feature-research.md) — 功能调研与路线图（9 个功能域、Phase 0–8）
- [`design/requirements/interactive-slides-gap.md`](../design/requirements/interactive-slides-gap.md) — 参考文件功能盘点与差距分析（含 schema 增补提案）
- [`design/requirements/assumption-validation.md`](../design/requirements/assumption-validation.md) — 四个架构假设的验证报告（A1–A4 实测数据）
- [`design/designs/design-schemes-plan.md`](../design/designs/design-schemes-plan.md) — 设计方案（Design Schemes）规划

### 技术规范（`docs/`）

- [`docs/deck-schema.md`](../docs/deck-schema.md) — 工程文件 JSON Schema 总结（机器可读版：[`deck.schema.json`](../docs/deck.schema.json)）
