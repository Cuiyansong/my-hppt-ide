# 工程文件 JSON Schema 总结

> 文件：`gpui-demo/decks/deck.hppt.json` · 机器可读版：[`deck.schema.json`](./deck.schema.json)（draft 2020-12）
> 真相来源：`gpui-demo/src/model.rs`（模型 + `validate()`）与 `render.rs`（模型 → HTML/CSS 的映射）

## 1. 结构总览

```jsonc
{
  "version": 1,
  "meta":  { "title", "w", "h" },
  "theme": { "colors": { "bg","fg","accent","muted" }, "fonts": { "heading","body" } },
  "css":   "",                  // 用户 CSS（样式控制台）
  "js":    "",                  // 用户 JS（脚本控制台）
  "styles": {                   // 命名样式（类）：名字 → CSS 声明
    "card": { "border": "2px solid #38bdf8", "padding": "24px 32px" }
  },
  "slides": [
    {
      "id": "s1",
      "layout": "title",        // title | content | closing
      "notes": "",
      "elements": [
        { "id": "s1-e0", "frame": { "x","y","w","h","rot" },
          "props": { "type": "shape", "fill": "var(--accent)", "radius": 4 },
          "style": { "background": "linear-gradient(90deg,#38bdf8,#818cf8)" } },
        { "id": "s1-e1", "frame": { … },
          "props": { "type": "text", "text": "…", "size": 64, "weight": 700,
                     "color": "var(--fg)", "align": "left" },
          "style": { "border-radius": "16px" },        // 元素级 CSS
          "classes": ["card"] }                        // 引用命名样式
      ]
    }
  ]
}
```

## 2. 字段表

### 顶层 Deck

| 字段 | 类型 | 必填 | 默认 | 说明 |
| --- | --- | --- | --- | --- |
| `version` | int | 否 | `1` | 格式版本，目前恒为 1 |
| `meta` | object | 否 | 见下 | 文档元信息与画布尺寸 |
| `theme` | object | 否 | 见下 | 主题（输出成 CSS 变量） |
| `css` | string | 否 | `""` | 用户 CSS，随工程保存、导出时带上 |
| `js` | string | 否 | `""` | 用户 JS，每次渲染后重跑、导出时执行 |
| `outline` | string | 否 | `""` | 概要（Markdown 文本，**内容层真相**）；空字符串不写进 JSON；上限 64000 字符，见 §2.15 |
| `slides` | array | 否 | `[]` | **至少 1 页**（`validate` 检查） |
| `styles` | object | 否 | `{}` | **命名样式（类）**：名字 → CSS 声明表，见 §2.6；空时不出现在 JSON 里 |
| `chrome` | object | 否 | 全开（六项默认都 true） | 放映界面开关：`progress` / `dots` / `counter` / `nav` / `outline` / `hint`，见 §2.7 |

### `meta`

| 字段 | 类型 | 默认 | 说明 |
| --- | --- | --- | --- |
| `title` | string | `未命名演示` | 导出 HTML 的 `<title>` |
| `w` / `h` | number | `1280` / `720` | 画布逻辑尺寸（px）；输出成 `--w` / `--h` |

### `theme.colors` / `theme.fonts`

| 字段 | 默认 | 输出 CSS 变量 |
| --- | --- | --- |
| `colors.bg` | `#0f172a` | `--bg` |
| `colors.fg` | `#e2e8f0` | `--fg` |
| `colors.accent` | `#38bdf8` | `--accent` |
| `colors.muted` | `#94a3b8` | `--muted` |
| `fonts.heading` | `system-ui, -apple-system, "PingFang SC", sans-serif` | `--font-heading` |
| `fonts.body` | 同上 | `--font-body` |
| `light.{bg,fg,accent,muted}` | 无（可选） | 输出 `html[data-theme="light"]{--bg:…;}`，只写要改的键 |
| `mode` | `dark` | 初始主题，写进 `<html data-theme="…">`（S4） |
| `remember` | `true` | 用 `localStorage['hppt-theme']` 记住切过的主题（S4） |

### `slides[]`

| 字段 | 类型 | 必填 | 默认 | 说明 |
| --- | --- | --- | --- | --- |
| `id` | string | **是** | — | 全 deck 唯一（如 `s1`） |
| `layout` | enum | 否 | `content` | `title` \| `content` \| `closing`；**只作模板**（「切换版式」时按它重建元素） |
| `type` | enum | 否 | 由 layout 推导 | `cover` \| `section` \| `toc` \| `content` \| `thanks`；**渲染语义**，输出成 `<section data-type>`，见 §2.7 |
| `name` | string | 否 | 首个文本首行 | 大纲/目录标题，输出成 `data-title` |
| `notes` | string | 否 | `""` | 演讲者备注 |
| `elements` | array | 否 | `[]` | **数组顺序 = z 序**（越靠后越上层） |

### `elements[]`

| 字段 | 类型 | 必填 | 说明 |
| --- | --- | --- | --- |
| `id` | string | **是** | 全 deck 唯一（跨页也唯一）。约定：生成元素 `{slide}-e{n}`，新增元素 `{slide}-x{n}` |
| `frame` | object | **是** | 画布绝对坐标（见下） |
| `props` | object | **是** | 由 `type` 决定形状（tagged union）+ 内容属性 |
| `style` | object | 否 | **元素级 CSS 声明**（属性名 → CSS 值），见 §2.5；空对象时不写入 JSON |
| `classes` | string[] | 否 | **命名的样式类**（引用 `deck.styles` 的键），见 §2.6；空数组时不写入 JSON |
| `step` / `focusable` / `stepEffect` | — | 否 | 步骤与聚焦，见 §2.8 |
| `action` / `focusGroup` | — | 否 | 点击行为与聚焦分组，见 §2.11 |
| `foldable` / `states` / `transition` | — | 否 | 折叠与交互态，见 §2.11 |

### `frame`

| 字段 | 类型 | 必填 | 默认 | 说明 |
| --- | --- | --- | --- | --- |
| `x` `y` | number | **是** | — | 画布逻辑坐标 px；**可以为负或超出画布**（不校验，溢出不裁） |
| `w` `h` | number | **是** | — | ≥ 0（`validate` 检查）；渲染时 `box-sizing: border-box` |
| `rot` | number | 否 | `0` | 角度 deg → `transform: rotate()` |

### `props`：两种元素类型

**`type: "text"`**

| 字段 | 类型 | 必填 | 约束 | 说明 |
| --- | --- | --- | --- | --- |
| `text` | string | 是 | — | 纯文本，`\n` 直接存（`white-space: pre-wrap`） |
| `size` | number | 是 | `6..=400` | 字号 px |
| `weight` | int | 是 | — | 字重（400 / 700 常用；**未校验**） |
| `color` | Color | 是 | 见 §3 | `var(--fg)` 等 |
| `align` | enum | 是 | `left`\|`center`\|`right` | 文本对齐 |

**`type: "shape"`**

| 字段 | 类型 | 必填 | 约束 | 说明 |
| --- | --- | --- | --- | --- |
| `fill` | Color | 是 | 见 §3 | 纯色/变量（渐变、图片填充未支持） |
| `radius` | number | 是 | — | 圆角 px |

### 2.5 `style`：元素级 CSS 声明（CSS 属性名 → 值）

```jsonc
"style": {
  "border": "2px solid #38bdf8",
  "padding": "24px 32px",
  "background": "linear-gradient(135deg, rgba(56,189,248,.35), rgba(129,140,248,.15))",
  "border-radius": "16px",
  "letter-spacing": ".3px"
}
```

**为什么是 map 而不是一堆字段**：`border` / `padding` / `background` 这类属性无穷无尽，
逐个建字段会让 schema 迅速膨胀；用「CSS 属性名 → CSS 值」的 map，新增能力不需要改模型。

**渲染位置**：追加在该元素的类规则里 **typed props 之后** ——
```css
.e-s1-e1{left:96px;…;font-size:64px;color:var(--fg);text-align:left;   /* ← props 生成 */
         border:2px solid #38bdf8;padding:24px 32px;background:linear-gradient(…);} /* ← style */
```
所以 `style` 可以**覆盖** `fill` / `radius` / `color` / `align`（同名声明后者胜），`props` 继续服务 UI 绑定。

**白名单**（79 个，属性名与 CSS 完全一致、小写；`src/model.rs` 的 `STYLE_WHITELIST`）：

| 组 | 属性 |
| --- | --- |
| 背景 | `background` `background-color` `background-image` `background-size` `background-position` `background-repeat` `background-clip` `background-blend-mode` |
| 边框/轮廓 | `border` `border-width` `border-style` `border-color` `border-radius` `border-top/right/bottom/left` `border-*-radius` ×4 `outline` `outline-width/style/color/offset` |
| 内外边距 | `padding` `padding-top/right/bottom/left` `margin` `margin-top/right/bottom/left` |
| 布局 | `display` `flex-direction` `flex-wrap` `flex-grow` `flex-shrink` `order` `align-items` `align-content` `align-self` `justify-content` `justify-items` `gap` `row-gap` `column-gap` `grid-template-columns` `grid-template-rows` |
| 文字 | `font-family` `font-size` `font-weight` `font-style` `font-variant` `letter-spacing` `line-height` `text-align` `text-decoration` `text-transform` `text-indent` `text-shadow` `white-space` `word-break` `overflow-wrap` |
| 盒子/效果 | `opacity` `box-shadow` `overflow` `overflow-x` `overflow-y` `box-sizing` `aspect-ratio` `mix-blend-mode` `filter` `backdrop-filter` `clip-path` `isolation` |

**刻意不在白名单**（由别的真实来源控制，避免双真相）：
`position` `left` `top` `right` `bottom` `inset` `width` `height` `min-*` `max-*` `transform` `translate` `rotate` `scale` `z-index`
→ 几何归 `frame`，旋转归 `frame.rot`，层级归 `elements` 数组顺序。

**值校验**：非空、≤200 字符、不含 `; { } < > \` 与换行、不含 `url(` `expression(` `javascript:` `@import`。
（值本身的 CSS 合法性交给浏览器判断；注意 `style.color` 不像 `props.color` 那样强制 hex。）

**UI**：选中元素后，右侧「元素样式（CSS 属性名）」输入框可写多条声明
（`border:2px solid #38bdf8; padding:12px`），写进白名单外的属性会在状态栏提示
`已忽略：left（不支持或由 frame 控制）`。切换选中会自动回填该元素的 style。

**渐变填充**：`Props.Shape.fill` 现在也接受渐变（`linear-gradient()` / `radial-gradient()` / `conic-gradient()`），
既可以直接写在 `fill`，也可以写 `style.background`（后者胜）。

### 2.6 命名样式 / 类（`deck.styles` + `element.classes`）

```jsonc
"styles": {                                  // 全 deck 共享，字典序
  "card": {
    "border": "2px solid #38bdf8",
    "padding": "24px 32px",
    "border-radius": "14px",
    "background": "linear-gradient(135deg, rgba(56,189,248,.28), rgba(129,140,248,.10))"
  }
},
"arrays": …,
"classes": ["card"]                          // 元素上引用 → DOM 多一个 c-card 类
```

**渲染**：`deck.styles` 的每个条目 → `.c-{name}{…}`；元素 DOM 的 class 变成
`el el-text e-s1-x3 c-card`。

**规则顺序（权重）**——三段都在该页的 `<style>` 里，单类选择器特异度相同，后写者赢：

```
① .e-{id}  props 规则（frame + text/shape 属性）
② .c-{name} 命名样式（deck.styles，按键名字典序）
③ .e-{id}  元素级 style
④ #user-css  用户全局 CSS（整篇最后）
```

即 **props < 类 < 元素 style < 用户 CSS**。所以：类能覆盖 `fill`/`radius`/`color`/`align`，
而某个元素想特化就在自己的 `style` 里写（元素 style 一定赢过类）。
多个类冲突时按**名字字典序**后者胜（无 `classes` 顺序语义；要精确控制就用元素 `style`）。

**类名规则**：`^[a-z0-9][a-z0-9-]{0,31}$`（小写字母/数字/连字符，首字符非连字符，≤32）。

**白名单**：类的声明表与元素 `style` 共用同一份 79 项白名单与值校验（见 §2.5）。

**UI**：
- 控制台一行：`类名` + `CSS` + 「保存为类」→ 写入/覆盖 `deck.styles`（CSS 留空再保存 = 删除该类，并从所有元素上摘掉）
- 选中元素后，属性面板「命名样式（类）」输入空格分隔的名字（`card muted`）；未定义的类会被拒并在状态栏提示
- 控制台显示「已有样式类：card  muted …」

### 2.7 放映 chrome 与页型（S1）

**`slide.type`**（渲染语义）与 **`slide.layout`**（模板）分工：

| | layout | type |
| --- | --- | --- |
| 作用 | 「切换版式」时重建元素的模板 | 输出 `<section data-type>`，供 CSS/JS 分支与大纲分组 |
| 取值 | `title` / `content` / `closing` | `cover` / `section` / `toc` / `content` / `thanks` |
| 缺省 | `content` | 由 layout 推导：`title→cover`、`closing→thanks`、其它→`content` |

**`slide.name`** → `data-title`（`name` 为空取第一个文本元素首行，再空取 `id`）。目录抽屉就靠它。

**`deck.chrome`**（导出壳的放映界面开关，六项缺省都为 `true`）：

```jsonc
"chrome": { "progress": true, "dots": true, "counter": true,
            "nav": true, "outline": true, "hint": true }
```

| 键 | 对应标记 | 行为 |
| --- | --- | --- |
| `progress` | `#progress` | 顶部 3px 进度条，宽度 `(i+1)/n`，`.26s` 过渡 |
| `dots` | `.dots i` | 底部圆点，三态 `on / done`，点击跳页 |
| `counter` | `#pg` | 右下角 `3 / 25` |
| `nav` | `[data-nav=prev|next]` | 上一页/下一页按钮，首末页 `disabled` |
| `outline` | `#outline-btn` + `#outline li` | 目录抽屉：列出所有 `data-title`，当前页高亮，点击跳页 |
| `hint` | `.hint` | 左下角快捷键提示 |

**CSS 兼容性（`-webkit-` 前缀）**：`webkit_prefix_css()` 在**输出时**统一处理，不需要写在 deck 数据里。
它只改写「声明块最内层」的声明，注释 / 选择器 / `@media` / `@keyframes` / 自定义属性 `--x` 原样保留；
按 `;` 切声明时会跳过引号与括号内的 `;`（`content:"a;b"`、`url(a;b.png)` 不会被切坏）；重复跑是幂等的。

会补前缀的属性（`WEBKIT_PREFIXED`）：

| 分组 | 属性 |
| --- | --- |
| 变换 / 过渡 / 动画 | `transform` `transform-origin` `transform-style` `transition` + 4 个长写 `animation` + 8 个长写 `backface-visibility` `perspective` `perspective-origin` |
| 毛玻璃 / 滤镜 / 裁剪 | `backdrop-filter` `filter` `clip-path` `mask` `mask-image` `mask-size` `mask-repeat` `mask-position` `mask-clip` `mask-origin` `mask-composite` `mask-mode` |
| 文字 / 背景 | `background-clip` `background-size` `background-origin` `line-clamp` `text-size-adjust` |
| 交互 / 形状 | `user-select` `appearance` `box-sizing` `box-shadow` `border-radius` + 4 个圆角长写 |

**故意不做的**：flex 家族（2009 版 `-webkit-box-flex` 语义不同，现代 Safari 早已支持无前缀）；
已经是 webkit 专有形式的属性（`-webkit-text-fill-color`、`-webkit-line-clamp`）不需要也不该再前缀，
渐变文字类的 `-webkit-background-clip` 现在也由这个统一前缀器生成（不再手写，避免重复声明）。

**导出壳快捷键**：`→ ↓ Space PageDown` 下页 / `← ↑ PageUp` 上页 / `Home` `End` / `O` 目录 / `Esc` 关目录 /
`T` 切主题（需 `theme.light` 非空）/ `F` 全屏。点击页面空白 = 下一页；点 chrome 元素不翻页。

**主题切换**：`theme.light` 存在时导出壳会渲染 `#theme-btn`，按 `T` 或点按钮在 `html[data-theme]` 上切换，
并写 `localStorage['hppt-theme']`。

### 2.8 过渡与步骤（S2）

**`deck.transition`**（翻页过渡）

```jsonc
"transition": { "type": "slide-y", "distance": 14, "duration": 340, "easing": "ease", "directionAware": true }
```

| 键 | 取值 | 说明 |
| --- | --- | --- |
| `type` | `fade` \| `slide-y` \| `slide-x` \| `none` | 位移轴；`fade` 只改透明度，`none` 时长强制 0 |
| `distance` | 0–240 px | 起始位移（`slide-*` 用） |
| `duration` | 0–3000 ms | 过渡时长 |
| `easing` | CSS timing-function | 如 `ease` / `cubic-bezier(...)` |
| `directionAware` | bool | 前进从下（或右）进、后退从上（或左）进；关闭后永远同一方向 |

实现：`.slide` 常驻 `opacity/visibility/transform` 过渡；缩放走 `--k`，居中偏移走 `--tx/--ty`，
位移走 `--ex/--ey`，所以 `transform: translate(var(--tx),var(--ty)) scale(var(--k)) translate(var(--ex),var(--ey))` 能叠加。
`--tx/--ty` 取整到设备像素（分数偏移会让合成层被双线性重采样 → 文字发虚）。
后退时进入页加 `.from-top` 取反向位移。

**步骤与聚光灯**

```jsonc
// Slide
"stepMode": "reveal",   // none | reveal | focus
"spotlight": false,     // 有当前步/聚焦项时把其余元素淡化到 .34

// Element
"step": 2,              // 第 N 步出现（1 起；0 = 一开始就在）；同号一起出现
"focusable": true,      // 卡片/指标类，focus 模式的候选（data-focusable）
"stepEffect": "fade-up" // fade-up（默认：淡入 + 上移 14px）| fade | none
```

| stepMode | 进入该页时 | 每按一次前进 |
| --- | --- | --- |
| `reveal` | 带 `data-step` 的元素全部隐藏 | 依次显示第 1、2、3… 组；走完才翻页。当前组第一个元素加 `.step-current`（描边） |
| `focus` | 带 `data-step` 的元素**全部显示** | 依次给第 1、2、3… 组加 `.active`（发光）并把页加 `.spotlight`（其余淡化到 `.34`）；走完才翻页 |

- 前进/后退都**先走步骤再翻页**：`←` 会先退回上一步，退无可退才回上一页
- 翻页/跳页（圆点、目录、`Home/End`）会把目标页步骤重置
- 过渡用 `translate`/`opacity`，与元素自身的 `transform: rotate()` 不冲突（用 `translate` 属性而不是 `transform`）
- 打印时强制展开所有步骤（`opacity:1`）

### 2.9 自动播放（S3）

```jsonc
"autoplay": {
  "enabled": true,          // 导出壳渲染播放按钮 + 响应 P 键
  "autoStart": true,        // 载入后自动开始
  "autoStartDelay": 0.8,    // autoStart 延迟（秒）——避免打开就跳页
  "defaultDuration": 2.0,   // 每个步骤停留秒数
  "slideDelay": 1.5,        // 步骤走完到翻页的停顿秒数
  "slides": {               // 按 slide id 覆盖
    "s4": { "focus": true, "order": [2,1,3], "durations": [1.5, 2.5, 2.0] }
  }
}
```

| 行为 | 说明 |
| --- | --- |
| 开始/暂停 | `P` 键或 `[data-nav="play"]` 按钮；播放中按钮变 ⏸ 并加 `.playing` |
| 播放顺序 | 进入页 → 按 `order`（缺省按 step 升序）逐组 `revealNext` / `focusNext`，每组停留 `durations[k]` 或 `defaultDuration` |
| 页间 | 步骤走完再等一个 `defaultDuration`，然后 `slideDelay`，再翻下一页；末页自动停 |
| `focus: true` | 该页按 focus 走（全部在场 → 轮流高亮）；数组则只轮播指定步号 |
| 令牌取消 | 每次开始/停止 `apToken++`，旧 `setTimeout` 回调立即失效，不会「暂停后还在跳」 |
| 手动打断 | 键盘翻页、点击、圆点/目录跳页都会停止播放（`show()` 由自动播放调用时不打断） |

**与参考实现的差异**：参考的键盘翻页不停自动播放、我们的停（避免「手一碰就乱跳」）。
`autoStartDelay` 与参考一致默认 0.8s。

### 2.10 主题模式与首屏防闪（S4）

```jsonc
"theme": {
  "mode": "dark",                     // 初始主题
  "remember": true,                   // 记住用户切过的主题
  "colors": { "bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd" },
  "light":  { "bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078" }
}
```

**首屏防闪**：导出 HTML 的 `<head>` 里、`</style>` 之后放一段内联脚本：

```html
<script>try{var m="dark",r=true;var s=r?localStorage.getItem('hppt-theme'):null;
document.documentElement.dataset.theme=(s||m);}catch(e){}</script>
```

它早于首次绘制执行，所以不会先画深色再跳浅色。导出壳 JS 初始化时**只同步按钮图标**，不再覆盖 `data-theme`。

| 行为 | 说明 |
| --- | --- |
| 载入 | `data-theme` = `remember ? (localStorage 里存的 ?? mode) : mode` |
| `T` 键 / 主题按钮 | 在 `dark`↔`light` 之间切换；`remember=true` 时写 `localStorage['hppt-theme']`，`false` 时只改当前页 |
| chrome 变量 | `--chrome-bg/--chrome-fg/--chrome-line/--dot/--hint` 在 `html[data-theme="light"]` 下自动切一套 |
| 需要 `theme.light` 吗 | `T` 键与主题按钮只在 `theme.light` 非空时出现；`mode:"light"` 本身不要求有 `light`（配合自定义 CSS 也能用） |

### 2.11 交互：点击行为 / 折叠 / 交互态（S5）

```jsonc
// 点击聚焦（同页互斥，再点取消）
{ "action": { "type": "focus" }, "focusGroup": "g1" }

// 跳页 / 切换另一个元素
{ "action": { "type": "goto", "slide": "s6" } }
{ "action": { "type": "toggle", "target": "s3-x1" } }

// 折叠开关（点它显示/隐藏 targets）
{ "foldable": { "targets": ["s3-x1", "s3-x2"], "expanded": false,
                "more": "展开更多 ▼", "less": "收起 ▲" } }

// hover / active 样式 + 过渡
{ "states": { "hover": { "border-color": "#22d3ee", "transform": "translateY(-2px)" },
              "active": { "box-shadow": "0 0 0 1px #22d3ee" } },
  "transition": { "duration": 220, "easing": "ease",
                  "properties": ["border-color", "transform", "box-shadow"] } }
```

| 机制 | 行为 |
| --- | --- |
| `action: focus` | 点击切换自身 `.active`；slide.spotlight=true 时其余 `[data-action=focus]` 淡化到 `.34`；再点取消 |
| `focusGroup` | **扁平模型的关键**：一张卡片 = 底形状 + 文字两个元素，同组一起 `.active` / 一起淡化（点任一成员都生效） |
| `action: goto` | 跳到 `slide` 指定的页（并停自动播放） |
| `action: toggle` | 切换 `target` 元素的 `.fold-hidden` |
| `foldable` | 点触发元素切换 `targets` 的 `.fold-hidden`，触发元素（文本）的文案在 `more`/`less` 间切换 |
| `states` | 输出 `.e-{id}:hover{…}` / `.e-{id}.active{…}`（白名单同 `style`，**另允许** `transform/translate/scale/rotate`） |
| `transition` | 写进 `.e-{id}` 的 `transition:`；`properties` 留空则取 hover∪active 的键 |

**扁平模型的限制**：卡片是「底 + 文字」两个兄弟元素，没有父子关系 —— 用 `focusGroup` 把它们绑成一组；
`foldable` 用 `targets` 显式列出被折叠的元素（而不是「子元素」）。

### 2.12 表格元素与额外主题变量（S7，为逐页还原参考样例而加）

**`props.type: "table"`**

```jsonc
{ "frame": { "x": 59, "y": 420, "w": 1162, "h": 245 },
  "props": { "type": "table",
             "header": ["维度", "常见 AI 编程工具", "Pi"],
             "rows": [["定位", "预设固定的工作流", "可组装的最小内核"]],
             "size": 13.44, "stripe": false },
  "classes": ["table"] }
```
渲染成 `el-table > table`（`thead` + `tbody`）；表头用 `--accent`，偶数行可开斑马纹。列数必须一致（`validate` 检查）。

**`theme.vars` / `theme.light.vars`**

```jsonc
"theme": {
  "colors": { "bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd" },
  "vars": { "violet": "#a78bfa", "line": "rgba(148,163,184,.16)", "card": "rgba(15,25,48,.72)",
            "glow-1": "rgba(59,130,246,.18)", "shadow": "0 18px 50px rgba(0,0,0,.45)" },
  "light": { "bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078",
             "vars": { "line": "rgba(15,23,42,.12)", "card": "rgba(255,255,255,.88)" } }
}
```
`vars` 的名字不带 `--`，输出成 `:root{--violet:…;--line:…}`；`light.vars` 只写要覆盖的键。
这样参考样例那套 `--cyan/--violet/--card/--line/--glow-1…` 令牌能 1:1 搬进 schema，而不是塞进 `css` 黑盒。

### 2.13 编辑器 UI（S6）

右侧面板拆成三个标签页（不再需要滚动）：

| 标签 | 内容 |
| --- | --- |
| **文档** | 标题 / 正文 / 演讲者备注 / 版式（3 选 1）/ 加元素（文本、矩形） |
| **元素** | 选中元素信息（id / 位置尺寸 / 类型）+ 删除 / 上移 / 下移 + 元素样式 CSS + 命名样式类 + **步骤** + **可聚焦** + **点击行为** |
| **放映** | 本页步骤模式（无/逐个/聚焦）+ 聚光灯 + 过渡类型（淡入/纵滑/横滑/无）+ 「时长ms 位移px」+ 方向感 + 自动播放（启用/自动开始）+ 「每步秒 停顿秒」+ 放映界面 6 开关 + 主题（暗/亮/记住） |

控件都是「改模型 → `push_preview`」：解析失败的输入（如 `goto` 少了页 id）只在状态栏提示，不改模型。

### 2.14 导出壳的其它交互（#11 / #12）

| 功能 | 行为 |
| --- | --- |
| 点击分区 | 点击 **左 32%** 宽度 → 上一页；其余 → 下一页；点 chrome（nav/圆点/目录/计数/按钮）不翻页 |
| 触摸滑动 | 单指 `touchstart/touchend`，横向位移 ≥ 56px 且 |dx|>|dy| → 左滑下一页 / 右滑上一页 |

### 2.15 概要（`deck.outline`）

**大纲是内容层的真相（Markdown 文本），幻灯片是呈现层的真相（元素 JSON）。**

- 字段：`deck.outline: string`（默认 `""`，空则不序列化）；随工程一起保存/打开。
- 方言（与 `model::slides_from_markdown` 完全一致）：`#` / `##` / `###` **后跟一个空格**各起一页，
  其后到下一个标题之间的文字作正文；`####` 及更深不算开页。
- 解析统计：`model::outline_stats(&str) -> OutlineStats { pages, bullets, warnings }`
  （告警：`##标题` 缺空格、标题后没文字、没有任何标题页）。
- 反推：`model::outline_from_deck(&Deck) -> String` —— 每页 `## {页标题}`，该页每个文本元素一行 `- {文字}`
  （不用 `#`，因为 `#` 也会开一页，会多出一页）。
- 校验：`outline` 字符数 ≤ `OUTLINE_MAX_CHARS`（64 000）；不含 NUL。
- 导出件不受影响：`render.rs` 不读 `outline`。

## 3. 校验规则（`validate()`）

在**载入**、**保存**、**导出**前都会跑；返回一组可读错误，非空则拒绝。

| 规则 | 说明 |
| --- | --- |
| 至少 1 页 | `slides` 非空 |
| 幻灯片 id 唯一 | 跨全 deck 检查 |
| 元素 id 唯一 | **一个全局集合**，跨页也查重（所以 `s1-e1` 与 `s2-e1` 合法但 `s1-e1` 重复不行） |
| `frame.w/h >= 0` | 宽高不能为负 |
| 字号 `6..=400` | 超出报错 |
| 颜色格式 | 必须匹配 `^(#[0-9a-fA-F]{6}|var\(--[A-Za-z0-9-]+\)|transparent)$`；**命名色（`white`/`red`）会被拒**（A2 验证抓出的静默丢失点） |
| `align` 枚举 | 只能是 `left` / `center` / `right` |
| 主题色格式 | `bg/fg/accent/muted` 同样走颜色校验 |
| `style` 属性名在白名单 | 否则报错：`样式属性 "left" 不在白名单（几何/层级请改 frame 或层级按钮）` |
| `style` 值合法 | 非空、≤200 字符、无 `;{}<>\` 换行、无 `url(`/`expression(`/`javascript:`/`@import` |
| `shape.fill` 格式 | `#rrggbb` / `var(--x)` / `*-gradient(...)` 之一 |
| 样式名合法 | `^[a-z0-9][a-z0-9-]{0,31}$` |
| `styles[*]` 的键/值 | 同样走属性白名单 + 值校验 |
| `classes` 里的名字 | 必须已在 `deck.styles` 定义，否则报错 `引用了未定义的样式类 .card` |
| `slide.type` | 非空时必须是 `cover/section/toc/content/thanks` 之一 |
| `theme.light.*` | 非空时必须是合法颜色（`#rrggbb` / `var(--x)` / `transparent`） |
| `table` 元素 | 字号 8–40；至少有表头或数据；各行与表头列数一致 |
| `theme.mode` | `dark` / `light` |
| `transition.type` | `fade/slide-y/slide-x/none` 之一 |
| `transition.distance` | 0–240 px；`duration` ≤ 3000 ms |
| `slide.stepMode` | 非空时必须是 `none/reveal/focus` |
| `element.step` | ≤ 50；`stepEffect` 必须是 `fade-up/fade/none` |
| `autoplay.defaultDuration` | 0.2–60 秒；`slideDelay` / `autoStartDelay` 0–30 秒 |
| `autoplay.slides` 的键 | 必须是本 deck 里存在的 slide id |
| `autoplay.slides[*].order` | 步号 ≥ 1；`durations` 每项 0.05–60 秒 |
| `action.goto.slide` | 必须是本 deck 存在的 slide id |
| `action.toggle.target` | 必须是本 deck 存在的元素 id |
| `foldable.targets[]` | 每个都必须存在 |
| `states.{hover,active}` | 键在样式白名单（另允许 transform/translate/scale/rotate 之一）；值合法 |
| `element.transition.duration` | ≤ 3000ms；`properties` 每项须在白名单或 transform/translate/opacity/all 中 |

**没校验但运行时可能出问题的**：`weight` 任意整数、`rot` 任意数、`text` 可空、`x/y` 可在画布外、`radius` 可负。

## 4. 模型 → HTML/CSS 的映射（`render.rs`）

| 模型 | 生成 |
| --- | --- |
| `x,y,w,h,rot` + props | `<style>.e-{id}{left:…;top:…;width:…;height:…;font-size:…;…}</style>` |
| `style`（元素级 CSS） | 该页 `<style>` 的第 ③ 段 → 可覆盖 `background`/`border-radius`/`color` 等 |
| `styles` + `classes` | 该页 `<style>` 的第 ② 段 `.c-{name}{…}`；元素 class 追加 `c-{name}` |
| `slide.type` / `slide.name` | `<section data-type="…" data-title="…">` |
| `theme.light` | `html[data-theme="light"]{--bg:…}`（只输出写了的键） |
| `chrome` | 导出壳里按开关输出 `#progress` / `.dots` / `#pg` / `.nav` / `#outline` / `.hint` |
| `transition` | `:root{--t-dist/--t-dur/--t-ease}` + `.slide` 的 opacity/translate 过渡规则 |
| `stepMode` / `spotlight` | `<section data-step-mode="reveal|focus" data-spotlight="1">` |
| `element.step` / `focusable` / `stepEffect` | `data-step="N"` / `data-focusable="1"` / `data-step-effect="fade"` |
| `autoplay` | 导出壳 `var AP={…}` 注入 + `[data-nav="play"]` 按钮 + setTimeout 驱动的步骤循环 |
| `theme.mode` / `remember` | `<html data-theme="…">` + `<head>` 内联防闪脚本 + `CFG.remember` 控制写不写 localStorage |
| `theme.vars` / `light.vars` | `:root{--name:value}` / `html[data-theme="light"]{--name:value}` |
| `props: table` | `el-table > table > thead/tbody`（表头用 `--accent`，行分隔用 `--line` 兜底色） |
| `action.goto` 语义 | **slide id**（`"s7"`），不是页码 —— 参考 HTML 的 `data-goto` 是 0 基下标，提取时已 +1 映射成 id（`bench/build_reference_deck.py`）；id 写法在增删页后不会错位 |
| `element.action` / `focusGroup` | `data-action="focus|goto|toggle"` + `data-goto` / `data-target` / `data-group` |
| `element.foldable` | 触发元素 `data-fold="id,id" data-fold-open data-more data-less`；目标 `data-fold-by` + 初始 `fold-hidden` |
| `element.states` / `transition` | `.e-{id}:hover{…}` / `.e-{id}.active{…}` + `.e-{id}{transition:…}` |
| 元素本体 | `<div class="el el-text e-{id}" data-id="{id}" data-type="text">…</div>` |
| `-webkit-` 前缀 | `render::webkit_prefix_css()` 给**所有生成的 CSS**（BASE/CHROME/EXPORT/PREVIEW/EDIT 常量、每页 `.e-*`/`.c-*`/`:hover`/`.active` 规则、`props`/`style`/`styles` 里的声明、以及 `deck.css`）自动补一份 `-webkit-` 声明，标准写法保留在后 |
| 目录面板滚动 | `#outline{position:fixed;inset:0;overflow-y:auto;overscroll-behavior:contain}` —— 条目多时**只滚面板**，`html/body` 不出现滚动条；`openOutline()` 用 `li.on.scrollIntoView({block:'center'})` 把当前页滚进视野 |
| 文字垂直居中 | `.el-text{display:flex;flex-direction:column;justify-content:center}` —— 文本块在 `frame` 框内**垂直居中**（框高常按多行/内边距给足，行高只有 1.2，不居中会贴框顶，pill/tag 看起来上偏） |
| `theme.colors/fonts`、`meta.w/h` | `:root{--bg:…;--fg:…;--accent:…;--muted:…;--font-heading:…;--font-body:…;--w:1280px;--h:720px}` |
| `css` | `<style id="user-css">…</style>`（**排在文档最后**，可覆盖元素类规则） |
| `js` | 预览：每次 `apply` 后 `new Function(js)()`；导出：`<script>try{…}catch(e){}</script>`，在翻页脚本之前 |
| 版式（`layout`） | **不参与渲染**；只在「切换版式」时按 `make_slide()` 重新生成 `elements` |

> 关键设计：**样式写在类规则而不是 inline style**，所以用户 CSS（同等特异度、后写）能赢；这也是为什么模型里没有 `class` / `style` 字段。

## 5. 版本与兼容

- **Schema 文档版本**：`deck.schema.json` 根级 `"version": "0.1.0"`（字符串，与软件版本同步维护）。Rust 侧 `schema_version()` 在编译期内嵌该文件并读取此字段，APP 状态栏 / 关于 / AI 上下文面板显示的都是它——改版本只需改这一处。
- **工程文件格式版本**：`version: 1`（整数，在 `properties` 里），目前没有迁移逻辑；改格式时在这里 bump。两者是不同的东西。
- **未知字段会被忽略**（serde 默认行为，没有 `deny_unknown_fields`）→ 旧版本读新文件不会炸，但新字段会静默丢失。
- **未知 `props.type` 会硬失败**（`serde` 无法匹配枚举）→ 加新元素类型必须同步改 Rust。
- 缺省值都靠 `#[serde(default)]`，所以手写 JSON 只给 `id` + `frame` + `props` 就能跑。

## 6. 最小可用示例

```json
{
  "slides": [
    {
      "id": "s1",
      "elements": [
        { "id": "s1-e0",
          "frame": { "x": 96, "y": 240, "w": 800, "h": 120 },
          "props": { "type": "text", "text": "Hello", "size": 64, "weight": 700,
                     "color": "#ffffff", "align": "left" } }
      ]
    }
  ]
}
```
（`version/meta/theme/css/js` 全部有默认值；`layout` 默认 `content`；`rot` 默认 0。）

## 7. 用 Schema 做校验/补全

`deck.hppt.json` 顶部加一行即可让支持 JSON Schema 的编辑器做补全与校验：

```jsonc
{
  "$schema": "../docs/deck.schema.json",
  "version": 1,
  …
}
```

Python 侧校验示例：

```python
import json, jsonschema
jsonschema.validate(json.load(open("decks/deck.hppt.json")),
                    json.load(open("docs/deck.schema.json")))
```

## 8. 外观方案（`theme.schemes`，P1+P2 已实现）

在 `theme` 之上可以有**多套可切换的方案**：颜色 / 字体 / 附加变量 / 命名样式覆盖。
切换机制复用现成的 `html[data-theme="<id>"]`（和 `dark`/`light` 完全同一条链路）。

```jsonc
"theme": {
  "mode": "dark",              // 默认方案 id（可以是 dark / light / 内置 jbf-* / 自定义）
  "remember": true,
  "schemes": {                 // 可选；内置方案不用写在这里
    "scheme-2": {
      "label": "方案 2",
      "colors": { "bg": "#FFFFFF", "fg": "#0A308F" },       // 只写要改的键
      "fonts":  { "body": "\"Microsoft YaHei\", sans-serif" },
      "vars":   { "card": "#EBF2FF", "violet": "#982AC4" },
      "styles": {                                          // 命名样式覆盖
        "h1-grad": { "background": "none", "color": "var(--fg)",
                     "-webkit-text-fill-color": "currentColor" },
        "card":    { "border-radius": "6px", "backdrop-filter": "none" }
      }
    }
  }
}
```

**内置方案**（`model::builtin_schemes()`，任何 deck 都能用，不写进文件）：

| id | 标签 | 取值 |
| --- | --- | --- |
| `dark` | 暗色 | 基准主题（`theme.colors`） |
| `light` | 亮色 | `theme.light`（deck 没写就没有这个方案） |
| `jbf-blue` | 科技蓝白 | 京北方规范：`bg #FFFFFF` `fg #0A308F` `accent #3660DE` `muted #595959`；微软雅黑；`card #EBF2FF`；**标题渐变 → 纯色**、卡片平面化（无毛玻璃/圆角 6px/无投影） |
| `jbf-dark` | 科技深蓝 | `bg #06122E` `fg #E8F0FF` `accent #4C8DFF` `muted #93A4C4`；保留渐变标题；卡片圆角 10px |

**输出映射**：

| 数据 | 输出 |
| --- | --- |
| `schemes[id].colors/fonts/vars` | `html[data-theme="id"]{--bg:…;--fg:…;--accent:…;--muted:…;--font-heading:…;--font-body:…;--k:v…}` |
| `schemes[id].styles.<class>` | `html[data-theme="id"] .c-<class>{…}`；**渐变文字类**还额外发 `html[data-theme="id"] .c-<class> > .tx > span{…}`（渐变画在内层 span 上） |
| 切换 | 导出壳 `T` 键 / `#theme-btn` 在**全部方案**间循环；`var SCHEMES=[…]`、`window.__schemes` 可读；`theme.mode` 是载入时的 `data-theme` |
| 编辑器 | 视图菜单「外观方案」列表；放映 tab：方案按钮组 / 复制 / 删除 / 标题样式（渐变·纯色·描边·色块） |

**编辑器语义**：点方案即切换并**立刻写回 `theme.mode`**（标脏，存盘后下次打开还是它）——不再有「查看态 / 设为默认」两段式；
复制出来的新方案也会直接成为当前方案。标题样式预设直接改当前方案的 `styles["h1-grad"]`。
编辑内置方案时会自动把它克隆进 `deck.schemes`（`Deck::ensure_scheme_mut`）。

**三处一致**：编辑视图（预览壳）、预览放映、导出 HTML 都用当前方案 ——
`preview_scheme` 与 `theme.mode` 同步（点方案 = 写回 `theme.mode`）：`push_preview` 每次都同步 `#theme-css` + `data-theme`，
`enter_preview` 用 `render::export_document_with_scheme(deck, preview_scheme, …)`，
「导出 HTML」用同一个函数（CLI 可用 `hppt-export --scheme <id>` 指定）。

校验：scheme id 只能 `[a-z0-9-]` 且首字符为小写字母/数字；颜色值走 `valid_color`；`theme.mode` 必须指向
存在的方案（`dark`/`light`/内置/自定义）。`light` 永远可用（没写 `theme.light` 覆盖时等同基准配色）。

回归：`bench/check_scheme.py`（25 项）—— 方案清单、`T` 循环、4 套方案的 `--bg/--fg/--accent/--muted`
解析值、科技蓝白的样式覆盖（标题纯色/卡片圆角/去毛玻璃/微软雅黑）、暗色仍保留渐变。

## 9. 还没进 Schema 的（下一步候选）

| 缺口 | 说明 |
| --- | --- |
| `image` / `code` / `html` 元素类型 | Phase 3+，一旦加就有各自的 props 分支 |
| 富文本 runs | 目前 `text` 是纯字符串，混排加粗需要用 `css` 或 `js` 兜 |
| 多选 / 分组 | 模型无 `group`、无 `selected`（选中态不进模型） |
| 撤销栈 | 无操作日志字段（目前靠 `decks/` 文件快照） |
| 字体子集/嵌入 | `fonts` 只有字族名，没有 base64 资源表 |

## 11. 渲染锐度：位移取整 + 缩放吸附

画布固定 1280×720，靠 CSS `transform` 缩放到窗口/面板大小，两处都做了「不把字边放到分数设备像素上」的处理
（`render.rs` 的 `IDE_JS::fit()` 与 `EXPORT_JS::fit()`，两边同一套规则）：

| 项 | 规则 | 原因 |
| --- | --- | --- |
| 居中偏移 | `tx = round(((vw - W·k)/2 + panX) · dpr) / dpr`（`ty` 同理），写进 `transform: translate(tx,ty) scale(k)` | 分数偏移会让合成的图层被双线性重采样，字边出现灰晕 |
| 缩放吸附 | 仅 **1x 屏（dpr ≤ 1.25）+ 放大适配（k ≥ 1）** 且 **缩水 ≤ 8%**（即 `k` 落在 1.00–1.09 / 1.50–1.63 / 2.00–2.17… 这类贴近整步的区域）：`k` 向下吸附到 0.5 步长（1.0 / 1.5 / 2.0…） | 1x 屏上 1.0 才是真正的 1 CSS px = 1 设备 px（最锐）；2x Retina、缩小适配（k < 1）**和远离整步的情况**（如 1.38）都保持原样**铺满窗口**（自适应优先，不为了锐利留出一大片边） |

**不吸附会不会糊？实测不会**（在外接 1x 屏上用独立 WKWebView 量：`transform: scale(1.414)` lapvar 6790、
`zoom: 1.414` 6865、`scale(1.0)` 7214 —— 三者同一水平，WebKit 会按最终有效尺寸重新栅格化字形，
不是把 1x 位图放大）。所以吸附只是「锦上添花」，吸不吸附都不会额外发虚；
真正的天花板是显示器像素密度（1x 屏没有 Retina 那份细节）。

**不再提供开关**：这套规则常开（编辑壳与导出壳同一段 `crispScale()`，没有 `crisp`/`CRISP` 变量，也没有菜单项）。
吸附只在「几乎不缩水」时发生，所以画面始终是尽量铺满窗口的；
和以前相比，多点几次缩放也不会出现「整块画布缩小留一圈边」的情况。


代价：1x 屏上 `k` 贴近整步时会有最多 8% 的留边（例如 1360×766 里 `k` 从 1.06 落到 1.0）；`k` 离整步远（例如 1875×1013 → `k`=1.38）就不吸附，画布仍然铺满窗口。
`bench/check_letterbox.py` 的 `crisp_k()` 就是这套规则的副本，12 组视口全过。
