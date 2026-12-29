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
┌──────────────────────────────────────────────────────────────┐
│ 文件  视图  帮助                          deck.hppt.json · 未保存 │
├──────────┬───────────────────────────────┬───────────────────┤
│ 幻灯片列表 │          预览 + 控制台          │      AI Chat      │
└──────────┴───────────────────────────────┴───────────────────┘
```

| 菜单 | 项（括号里是快捷键，绑定 Action 后自动显示） |
| --- | --- |
| **文件** | 新建文稿 ⌘N · 打开… ⌘O · ─── · 保存 ⌘S · 另存为… ⇧⌘S · ─── · 新建页 ⌘M · 删除页 · ─── · 上一页 ⌥⌘← · 下一页 ⌥⌘→ · ─── · 导入 Markdown 大纲… · ─── · 导出 HTML… ⌘E |
| **视图** | 预览放映（导出效果）⌘⇧P · ─── · 外观方案（暗色/亮色/科技蓝白/科技深蓝）· ─── · 画布 16:9（1280×720）/ 画布 4:3（1024×768）· ─── · 适应窗口 / 100% / 150% · ─── · 暗色主题 / 亮色主题 |
| **配置** | 大模型配置…（接口地址 / API Key / 模型 / 系统提示词，存 `~/.hppt-ide/config.json`，文件权限 600） |
| **帮助** | 快捷键 · 关于 my-hppt-ide |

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

**外观方案（theme.schemes）**：多套可切换的观感 —— 颜色 / 字体 / 附加变量 / **命名样式覆盖**，
全部输出成 `html[data-theme="<id>"] …`，切换复用 `data-theme` 链路（瞬时、不重排）。
内置 4 套：`dark` / `light` / **`jbf-blue`（科技蓝白，京北方规范：`#0A308F` 深蓝 + 微软雅黑 + 平面卡片 + 纯色标题）**
/ `jbf-dark`（科技深蓝）。编辑器里点方案即切换并**写回 `theme.mode`**（标脏，存盘后保留）；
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

### 导出对话框

点工具栏「导出…」会弹出对话框（不再直接写盘）：

| 字段 | 说明 |
| --- | --- |
| 导出目录 | 默认=当前工程所在目录；可手输，也可点「浏览…」用系统选目录 |
| 文件名 | 默认=`<工程名>.html`；改名即另存为；**没写 `.html` 会自动补上** |
| 导出 / 取消 | 导出后状态栏显示完整路径；取消则什么都不写 |

> 弹窗期间会**先隐藏预览 WebView**：`gpui-pre` 后端下原生 WebView 是子视图，会盖住同矩形的 GPUI 内容
> （见 `docs/assumption-validation.md` 的 A1 结论）。对话框关闭后自动恢复显示。
>
> **顶部下拉菜单（文件 / 视图 / 帮助）同理**：展开时先把 WebView 藏起来，否则菜单右半边会被
> WebView 盖掉（只会看到左侧一截）。菜单的 `on_open_change` 回调 → `App::set_menu_open`；
> 显隐统一由 `App::set_preview_visible` 按「请求值 ∧ 没有菜单/弹窗盖在上面」决定
>（`menu_open` / `dialog_open` 两个标记），所以「菜单项里弹对话框」这类嵌套也不会互相抢显示。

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
| `src/model.rs` | JSON 模型（Deck / Slide / Element）、3 种版式生成器、`add_text`/`add_shape`、`validate()` | 475 |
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
`border-radius`、`box-shadow`、`filter`… 共 79 个白名单属性，见 `model::STYLE_WHITELIST`）。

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

## 右侧面板：AI Chat

右侧现在是 **AI Chat 对话面板**：标题栏（`AI Chat` + `清空`）、消息列表（可滚动，用户 / AI 两条气泡）、
底部输入框 + `发送`按钮（Enter 发送、Shift+Enter 不发送）。

- 状态：`App::chat_msgs: Vec<ChatMsg>`（`ChatRole::{User, Assistant}`）、`chat_input: Entity<InputState>`。
- 发送：`App::send_chat()` 追加用户消息 → `cx.background_spawn` 里调 `call_model()`（**OpenAI 兼容 `/chat/completions`**，
  用系统 `curl`，不引额外依赖；带整段对话上下文 + `system_prompt`）→ 回复追加成 AI 消息；失败时把错误原文显示成一条 AI 消息。
  没配 API Key / 模型名时会提示去「配置 → 大模型配置…」填。
- 配置：`store::AiConfig { base_url, api_key, model, system_prompt }`，读写 `~/.hppt-ide/config.json`
  （`store::load_config()` / `store::save_config()`，写盘后 chmod 600）；默认
  `base_url=http://coder.devops.northking.net/v1`、`model=deepseek-v4.1-flash-1017`、`api_key` 留空由用户自己填。
  接口地址若已经写成 `…/chat/completions` 就不会再重复拼。
- 原来的「文档 / 元素 / 放映」三个标签页（标题/正文/备注/版式/加元素、元素样式/步骤/行为、过渡/自动播放/chrome/外观方案）
  已从 UI 上移除；对应的字段与方法仍留在 `main.rs` 里（`#[allow(dead_code)]` 标注），需要时可重新挂回菜单。

## 开发验证：driver

```bash
cargo build --features driver
GPUI_KIT_DRIVER=socket:/tmp/ide.sock ./target/debug/gpui-kit-demo &
printf 'find role:button\nclick label:新建\nscreenshot /tmp/x.png\nquit\n' | nc -U /tmp/ide.sock
```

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

- [`docs/ppt-editor-feature-research.md`](../docs/ppt-editor-feature-research.md) — 功能调研与路线图（9 个功能域、Phase 0–8）
- [`docs/assumption-validation.md`](../docs/assumption-validation.md) — 四个架构假设的验证报告（A1–A4 实测数据）
