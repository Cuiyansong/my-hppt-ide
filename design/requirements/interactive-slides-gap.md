# 参考文件功能盘点 & 与现有能力的差距（含 schema 增补提案）

> 参考文件：`示例-交互式幻灯片.html`（1022 行 / 49.8 KB / 25 页 / 单文件 / 无外部依赖）
> 对照对象：`my-hppt-ide` 当前实现（`gpui-demo/src/{model,render,main}.rs` + `docs/deck-schema.md`）
> 结论：参考文件强在**放映体验与交互**（过渡、步骤、聚焦、自动播放、目录/进度 chrome、双主题），
> 我们强在**编辑与工程化**（画布编辑、吸附、样式类、JS 控制台、JSON 校验、导出）。
> 下表的「差距」几乎全部落在 **schema 缺字段** 上——不是渲染不出来，而是模型里没有位置存这些信息。

---

## 1. 参考文件功能盘点

### 1.1 文档结构 / 页类型

| 功能 | 实现方式 | 计数 |
| --- | --- | --- |
| 语义化页类型 | `<section data-type="cover|section|toc|content|thanks">` | cover 2 / section 7 / toc 1 / content 16 / thanks 1 |
| 每页标题 | `data-title="…"`（也用于生成目录） | 25 |
| 页序号 | `data-index="0…24"` | 25 |
| 章节页大序号 | `.section-num`（01–06）+ `.section-title` | 6 |
| 目录页可点击条目 | `<button class="toc-entry" data-goto="1|6|10|13|17|20">` | 6 |
| 封面/结束页装饰 | `.badge`（顶部小标签）、`.tags`（页脚标签组，7 处）、`.thanks-sub` | — |
| 内容版式块 | `.kicker`（编号 1.1）、`.lead`（导语 15 处）、`.note`（提示条）、`.grid.g2/.g3`（12 处）、`.item`（卡片 56 处）、`.metric`（大数字）、`.table-wrap`（表格 4 处）、`.foldable` + `.fold-more`（折叠 9 处） | — |

### 1.2 放映 / 导航 chrome

| 功能 | 实现 |
| --- | --- |
| 键盘 | `→ ↓ Space PageDown` 下页；`← ↑ PageUp` 上页；`Home/End`；`Esc` 关抽屉；`F` 全屏；`T` 主题；`O` 目录；`P` 自动播放 |
| 点击翻页（分区域） | `clientX < innerWidth * 0.32` → 上一页，其余 → 下一页；点交互控件不翻页 |
| 触摸滑动 | `touchstart/touchend`，横向位移 ≥ 56px 且 |dx|>|dy| 才翻页 |
| 进度条 | `.progress` 宽度 = `(idx+1)/n`，`transition: width .26s` |
| 圆点导航 | `.dots i`，三态 `on / done`，可点击跳页，`on` 放大 1.25 |
| 计数器 | `.counter` → `3 / 25` |
| 上一页 / 下一页按钮 | `.nav button[data-nav=prev|next]`，首末页 `disabled` |
| 目录抽屉 | `.outline`（默认 `display:none`，`.open` 显示）：自动列出所有 `data-title`，当前页高亮，点击跳页 |
| 快捷键提示条 | `.hint`（`←/→ 翻页 · P 播放 · T 主题 · O 目录 · F 全屏`） |
| hash 路由 | 打开 `#3` 直达第 3 页（`history.replaceState` 同步） |
| 打印 | `@media print`：隐藏 chrome、所有页顺序铺开、`spotlight` 取消淡化、`transition:none` |

### 1.3 主题

| 功能 | 实现 |
| --- | --- |
| 明暗双主题 | `html[data-theme="dark|light"]` + 两套 CSS 变量（`--bg --cyan --ink …`） |
| 记忆主题 | `localStorage['jbf-hppt-theme']`，**`<head>` 内联脚本先设主题**避免首屏闪白 |
| 切换入口 | `.theme-btn`（☀/☾）+ `T` 键；`aria-label` 随状态变化 |
| 背景装饰层 | `.bg` 两层 `radial-gradient` 光晕 |

### 1.4 过渡与动画（重点）

| 功能 | 实现 | 细节 |
| --- | --- | --- |
| **翻页过渡** | `.slide{opacity:0; visibility:hidden; transform:translate3d(0,14px,0); transition:opacity .34s ease, transform .34s ease, visibility .34s}`；`.on{opacity:1; transform:none}` | 34ms×10 = 340ms，位移 14px |
| **方向感** | 后退时给进入页加 `.from-top`（`translate3d(0,-14px,0)`） | `show(n, dir)` 传方向 |
| **步骤显隐（build）** | `.steps-mode [data-step]{opacity:0; translateY(14px); transition:.5s}` → `.shown{opacity:1; transform:none}` | 未出场隐藏、出场淡入上移 |
| **当前步强调** | `.step-current{box-shadow:0 0 0 1px var(--hl-line)}` | 避免多个元素同时“高亮” |
| **轮流聚焦（spotlight）** | 元素 `.active`（加亮边框 + 发光 + `translateY(-2px)`）＋ 页 `.spotlight`；其余 `.shown:not(.active){opacity:.34}` | 优先级特意高于 `.shown` |
| **点击聚焦卡片** | 点 `.item/.metric` → 自身 `active`，同页其它取消，页加 `spotlight`；再点取消 | 同类互斥 |
| **表格行高亮** | `tbody tr.active{background:var(--hl-bg); box-shadow:inset 3px 0 0 var(--cyan)}` | 点行切换 |
| **折叠展开** | `.foldable:not(.fold-open) .extra{display:none}`；按钮文字 `展开更多 ▼ / 收起 ▲` | 由 JS 改 `textContent` |
| **hover 过渡** | 卡片 `border-color/transform/box-shadow .2s`、nav 按钮、圆点 `scale(1.25)`、主题/目录按钮 | 交互反馈 |
| **减弱动效** | 打印与媒体查询里 `transition:none !important` | — |

### 1.5 自动播放（最完整的交互机制）

```js
window.__AUTOPLAY__ = {enabled: true, autoStart: true, defaultDuration: 2.0,
                       slideDelay: 1.5, slides: {"4": {focus: true}}};
```

| 功能 | 说明 |
| --- | --- |
| 开关 | `P` 键 / `[data-nav=play]` 按钮；播放时按钮变 ⏸ 并加 `.playing` |
| 每页步骤收集 | `collectSteps(slide)`：`.grid/.foldable/.steps/.toc-list` 取其子元素，其它取 `slide.children`；`.extra` 排除 |
| **runPlain** | 按 `order` 顺序逐个 `.shown`；卡片类（`.item/.metric/.step/.toc-entry`）额外加 `.step-current` |
| **runFocus** | 卡片先一次性全部 `.shown`，再按序只高亮 `.active` + 页 `spotlight` |
| 每步时长 | `defaultDuration`（2s），可被 `slides[n].durations[]` 覆盖 |
| 页间停顿 | `slideDelay`（1.5s）后自动跳下一页 |
| 取消令牌 | `apToken++`，切页/停止时旧 `setTimeout` 回调失效，避免竞态 |

### 1.6 其它细节

| 项 | 说明 |
| --- | --- |
| 长页滚动 | `.slide{overflow-y:auto; overscroll-behavior:contain}` |
| 安全垂直居中 | `.slide > *:first-child{margin-top:auto}` + `:last-child{margin-bottom:auto}`（内容多时退化成 0，不裁顶） |
| 响应式字号 | 全套 `--fs-*: clamp(min, vw, max)` 令牌 |
| 可访问性 | 卡片 `tabindex="0"`、按钮 `aria-label` |
| 最大宽度 | `.slide > *{max-width:1180px}` 居中 |

---

## 2. 与 my-hppt-ide 的对比

### 2.1 我们已经有的（参考文件没有或更弱）

| 能力 | 我们的实现 |
| --- | --- |
| 画布编辑 | 选中框 + 8 把手拖拽/缩放、吸附参考线（8px 阈值）、层级上移下移、删除元素 |
| 元素模型 | `frame{x,y,w,h,rot}` + `props{text|shape}` + `style{CSS}` + `classes[]` |
| 样式系统 | 79 项 CSS 白名单、命名样式类 `.c-*`、权重 `props < 类 < 元素 style < 用户 css` |
| 工程文件 | `deck.hppt.json` 可 diff、`validate()` 校验（id 唯一/颜色/字号/白名单/类引用） |
| 双向通道 | WebView 页内编辑层 `window.__ide.*` + IPC（select/frame/ready/log） |
| 脚本/样式控制台 | `deck.js`（持久化、每次渲染后重跑）、`deck.css` |
| 导出 | 单文件 HTML、无外链、键盘翻页、点击翻页、`#hash` 直达某页、`F` 全屏、`@media print` 分页、右下角计数器 `#pg`（`3 / 25`） |
| 预览 | WebView 实渲染 + 自适应缩放（`transform: scale(k)`） |

### 2.2 缺失的（参考文件有、我们没有）——按域列出

| # | 缺失功能 | 影响 | 需要 schema 变更？ |
| --- | --- | --- | --- |
| 1 | **翻页过渡 + 方向感** | 放映从“硬切”变成有动效 | ✅ `deck.transition` |
| 2 | **步骤/渐进显示（build）** | 讲解节奏、内容逐条出现 | ✅ `element.step` + `slide.stepMode` |
| 3 | **轮流聚焦 / 聚光灯** | 讲解时突出当前要点 | ✅ `slide.spotlight` + `element.focusable` |
| 4 | **自动播放** | 无人值守的展示 / 录屏 | ✅ `deck.autoplay` |
| 5 | **可点击聚焦卡片** | 放映时交互式高亮 | ✅ `element.action`（`focus`） |
| 6 | **目录抽屉 + 跨页跳转** | 25 页时导航刚需 | ✅ `slide.name`（=data-title）+ `element.action`（`goto`） |
| 7 | **进度条 / 圆点 / 提示条**（计数器已有） | 放映 chrome 完整度 | ✅ `deck.chrome` |
| 8 | **明暗双主题 + 记忆** | 现场投影可读性 | ✅ `theme.mode` + `theme.light` |
| 9 | **折叠展开 / 表格行高亮** | 长内容收纳、表格精读 | ✅ `element.foldable` / `element.action` |
| 10 | **语义化页类型** | cover/section/toc/thanks 各有排版 | ✅ `slide.type`（现为 `layout`，只用于再版式化） |
| 11 | **触摸滑动翻页** | 平板/手机演示 | ✅ 已实现（纯 JS） |
| 12 | **分区域点击翻页** | 左 32% 回退 | ✅ 已实现（纯 JS） |
| 13 | **hover / active 反馈样式** | 交互可感知 | ✅ `element.states` |
| 14 | **响应式字号令牌** | 不同屏幕尺寸 | ⚠️ 可选（我们元素是固定 px，见 §4 备注） |
| 15 | **可访问性属性** | 读屏/键盘 | ✅ `element.aria`（低优先） |

> **进度**：S1（type/name/chrome）、S2（transition/step/spotlight）、S3（autoplay）已交付；
> S1–S6 全部交付；#11 触摸滑动、#12 左区点击回退也已实现（`bench/check_s5.py` 覆盖）。
>
> 说明：`#11 #12 #8 的记忆部分` 属于导出壳的 JS，**不需要模型字段**；
> 其余 12 项都需要先往 schema 里加东西，否则编辑器无处存、导出无处读。

---

## 3. Schema 增补提案

原则：**沿用现有风格**（`StyleMap` 复用的"CSS 属性名 → 值"、白名单校验、字段都有默认值、未知字段忽略、空值不写入 JSON）。

### 3.1 P0（最影响观感，建议先做）

#### ① `deck.transition`：翻页过渡

```jsonc
"transition": {
  "type": "slide-y",      // fade | slide-y | slide-x | none
  "distance": 14,         // px（slide-* 用）
  "duration": 340,        // ms
  "easing": "ease",
  "directionAware": true  // 前进从下进、后退从上进（参考文件用 .from-top 区分）
}
```

#### ② `element.step` + `slide.stepMode`：步骤与渐进显示

```jsonc
// Slide
"stepMode": "reveal",      // none | reveal（逐个出现）| focus（先全在场再轮流聚焦）
"spotlight": false,        // 轮到时其余元素淡化（opacity .34）

// Element
"step": 2,                 // 缺省/0 = 一开始就在；1..n = 第 n 步出现
"focusable": true          // 属于“卡片/指标”类，可被 focus 模式高亮
"stepEffect": "fade-up"    // fade-up（默认）| fade | none
```

渲染：导出壳给页加 `steps-mode`，元素带 `data-step`；`stepEffect` 决定初始位移（14px）与时长（500ms）。

#### ③ `deck.autoplay`：自动播放

```jsonc
"autoplay": {
  "enabled": true,
  "autoStart": true,
  "defaultDuration": 2.0,   // 每步秒数
  "slideDelay": 1.5,        // 页间停顿秒数
  "slides": {               // 键 = slide id
    "s4": { "focus": true, "order": [0,2,1], "durations": [1.5, 2.5, 2.0] }
  }
}
```

### 3.2 P1（导航与主题）

#### ④ `slide.type` / `slide.name`：语义页类型 + 大纲标题

```jsonc
"type": "cover",       // cover | section | toc | content | thanks（替代/扩展现 layout）
"name": "什么是 Pi",    // = data-title，目录与大钢靠它；缺省取第一个文本元素
"section": 1,          // 章节号（section 页显示 01/02…；content 页显示 kicker 1.1）
```

> 现状：`layout` 只在“切换版式”时用于重建元素，不参与渲染；`type` 要参与渲染（居中等）和目录生成。

#### ⑤ `deck.chrome`：放映界面元素开关

```jsonc
"chrome": {
  "progress": true, "dots": true, "counter": true,
  "nav": true, "hint": false, "outline": true
}
```

#### ⑥ `theme` 双主题

```jsonc
"theme": {
  "mode": "dark",                        // 初始主题
  "colors": { "bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd" },
  "light":  { "bg": "#f5f8fd", "fg": "#1e293b", "accent": "#0e7490", "muted": "#475569" },
  "remember": true                       // localStorage 记忆（导出壳行为）
}
```

> 需要 `colors` 支持「只覆盖部分值」：`light` 缺的键继承 `colors`。

### 3.3 P2（交互控件）

#### ⑦ `element.action`：点击行为

```jsonc
"action": { "type": "focus" }               // 点击聚焦自己（同页互斥，配合 spotlight）
"action": { "type": "goto", "slide": "s6" } // 跳页（目录条目）
"action": { "type": "toggle", "target": "s3-e9" } // 折叠另一个元素
"action": { "type": "row-highlight" }       // 表格行高亮（给表格类元素）
```

#### ⑧ `element.foldable`：折叠收纳

```jsonc
"foldable": { "expanded": false, "more": "展开更多 ▼", "less": "收起 ▲" }
// 其子元素用 "extra": true 标记被折叠部分
```

#### ⑨ `element.states`：交互态样式

```jsonc
"states": {
  "hover":  { "border-color": "#22d3ee", "transform": "translateY(-2px)" },
  "active": { "box-shadow": "0 0 0 1px #22d3ee, 0 0 26px -6px #22d3ee" }
},
"transition": { "duration": 200, "easing": "ease", "properties": ["border-color","transform","box-shadow"] }
```
> 结构与 `style` 完全一致（同一份 79 项白名单），渲染成 `.e-{id}:hover{…}`、`.e-{id}.active{…}`。

### 3.4 P3（可选）

| 项 | 提案 |
| --- | --- |
| 可访问性 | `element.aria = { "label": "上一页", "role": "button", "tabindex": 0 }` |
| 响应式字号 | `meta.fontScale = "fixed" \| "fluid"`；`"fluid"` 时导出壳把 px 换成 `clamp(min, vw, max)`（我们模型是固定 px，改造成本高，先不碰） |
| 演讲者备注放映 | `slide.notes` 已有，但导出壳未用；可加 `chrome.notes`（第二窗口/双屏） |

---

## 4. 与现有 schema 的冲突点 / 需要一并调整的地方

| 现有字段 | 问题 | 建议 |
| --- | --- | --- |
| `slide.layout: "title"|"content"|"closing"` | 与新的 `slide.type` 语义重叠 | 保留 `layout`（模板名，用于重建元素），新增 `type`（渲染语义）；或合并并做迁移 |
| `element.classes[]` / `.c-*` | 参考文件全是语义类名（`.item/.metric/.lead`） | 可以**直接用命名样式类**实现（`.item` → `.c-item`），无需新字段；只要把 `element.step/focusable` 等行为字段补齐 |
| 固定 px 画布 1280×720 | 参考文件是流式布局 + `clamp()` | 我们保持固定画布（PPT 语义）；需要响应式的页可用 `type:"html"` 逃生舱（未来） |
| 导出壳已有按键/点击/hash/打印/计数器 | 缺 `T/O/P/Esc`、进度条/圆点/目录/提示条、左区点击回退、触摸滑动 | 属于导出壳 JS 扩展，不改模型；开关走 `deck.chrome` |

---

## 5. 建议实施顺序

| 阶段 | 内容 | 预估 |
| --- | --- | --- |
| **S1** ✅ | `slide.type/name` + `chrome` + 导出壳补 chrome（进度/圆点/计数/目录/hint）+ `T`/`O`/`Esc` | 已交付：`bench/compare.py` 24/24 |
| **S2** ✅ | `transition` + `element.step` + `slide.stepMode/spotlight`（含 `.steps-mode` CSS 与键盘逐 step 前进） | 已交付：`bench/check_steps.py` 30/30 |
| **S3** ✅ | `autoplay`（runPlain / runFocus / 时长 / 页间停顿 / 令牌取消） | 已交付：`bench/check_autoplay.py` 20/20 |
| **S4** ✅ | `theme.mode/light/remember`（双主题 + localStorage + 首屏防闪） | 已交付：`bench/check_theme.py` 17/17 |
| **S5** ✅ | `element.action` + `foldable` + `states`（+ `focusGroup`） | 已交付：`bench/check_s5.py` 31/31（含 #11/#12） |
| **S6** ✅ | 编辑器侧 UI（三标签页：文档 / 元素 / 放映） | 已交付：driver 实测改模型并落盘 |

---

## 6. 一句话总结

参考文件的**交互与过渡全部可以映射到 6 个新增字段组**：
`deck.transition`、`slide.stepMode/spotlight` + `element.step/focusable`、`deck.autoplay`、
`element.action/foldable/states`、`deck.chrome`、`theme.mode/light`（外加 `slide.type/name`）。
其余（键盘、点击分区、触摸滑动、localStorage 记忆）属于**导出壳 JS**，不动模型。
