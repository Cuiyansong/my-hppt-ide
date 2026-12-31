# 工程文件 JSON Schema 总结

> 文件：`gpui-demo/decks/deck.hppt.json` · 机器可读版：[`deck.schema.json`](./deck.schema.json)（draft 2020-12）
> 真相来源：`gpui-demo/src/model.rs`（模型 + `validate()`）与 `render.rs`（模型 → HTML/CSS 的映射）

## 1. 结构总览

```jsonc
{
  "version": "0.1.0",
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
| `version` | string | 否 | `"0.1.0"` | 工程文件格式版本（与 `deck.schema.json` 根级 `version` 同步）；旧文件里的整数 `1` 加载时等价于 `"0.1.0"` |
| `meta` | object | 否 | 见下 | 文档元信息与画布尺寸 |
| `theme` | object | 否 | 见下 | 主题（输出成 CSS 变量） |
| `css` | string | 否 | `""` | 用户 CSS，随工程保存、导出时带上 |
| `js` | string | 否 | `""` | 用户 JS，每次渲染后重跑、导出时执行 |
| `outline` | string | 否 | `""` | 概要（Markdown 文本，**内容层真相**）；空字符串不写进 JSON；上限 64000 字符，见 §2.15 |
| `assets` | object | 否 | `{}` | **图片资产表**：内容哈希（sha256 前 16 位 hex）→ 完整 data URI。空时不出现在 JSON 里；见 §2.18 |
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
| `fonts.heading` | 同下“无衬线兜底栈” | `--font-heading` |

**字体降级**：降级链按「Apple（macOS/iOS）→ Windows → 常见中文 → Linux」混排，逐字形命中（macOS 用 `-apple-system`/`PingFang SC`，Windows 用 `"Segoe UI"`/`"Microsoft YaHei"`）。所有 `font-family`（`theme.fonts` / `scheme.fonts` / `styles` / `element.style` / `states`）输出时都会过一遍 `model::font_stack()`：
空值 → 默认无衬线栈；`var(--x)` 原样；多词字体名自动补引号；**末尾没有通用族时按“味道”补降级链**（等宽/衬线/无衬线，含中文与三大平台常见字体）。所以用户机器缺字体时会降级到系统常见字体，而不是回退成 Times。

| 味道 | 自动补的尾部 |
| --- | --- |
| 无衬线（默认） | `system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", "Helvetica Neue", Arial, "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei UI", "Microsoft YaHei", "Noto Sans SC", sans-serif` |
| 衬线（songti/simsun/georgia/times/宋体…） | `Georgia, "Times New Roman", "Songti SC", STSong, SimSun, "NSimSun", "Noto Serif SC", serif` |
| 等宽（mono/code/menlo/consolas…） | `ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Cascadia Mono", "Courier New", monospace` |
| `headings.h1`–`h5` | 见 §2.16（内置默认排版） | `.c-h1`–`.c-h5` |
| `fonts.body` | 同上（默认 = 无衬线兜底栈） | `--font-body` |
| `light.{bg,fg,accent,muted}` | `src/assets/themes.all.json` 的 `base.light.colors` | 输出 `html[data-theme="light"]{--bg:…;--fg:…;--accent:…;--muted:…;}`，逐键覆盖 base |
| `mode` | `dark` | 初始主题，写进 `<html data-theme="…">`（S4） |
| `remember` | `true` | 用 `localStorage['hppt-theme']` 记住切过的主题（S4） |
| `motion` | `true` | **动效总开关（默认开）**：`false` → 导出件里一条动效 CSS 都不发（`.slide::before` 光源斜扫、`m-shimmer` / `m-breathe` 全没有）；老 deck 没这个字段按 `true` |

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
| `action` / `focusGroup` / `hoverGroup` | — | 否 | 点击行为、聚焦/hover 分组，见 §2.11 |
| `foldable` / `states` / `transition` | — | 否 | 折叠与交互态，见 §2.11 |

### `frame`

| 字段 | 类型 | 必填 | 默认 | 说明 |
| --- | --- | --- | --- | --- |
| `x` `y` | number | **是** | — | 画布逻辑坐标 px；**可以为负或超出画布**（不校验，溢出不裁） |
| `w` `h` | number | **是** | — | ≥ 0（`validate` 检查）；渲染时 `box-sizing: border-box` |
| `rot` | number | 否 | `0` | 角度 deg → `transform: rotate()` |

### `props`：四种元素类型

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

**`type: "table"`** / **`type: "image"`** 见 §2.12 / §2.18。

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

**白名单**（81 个，属性名与 CSS 完全一致、小写；`src/model.rs` 的 `STYLE_WHITELIST`）：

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
| `outline` | `#outline-btn` + `#outline li` | 目录抽屉：**只列章节页**（`data-type="section"`，条目文字取 `data-title`）；**编号 = 章节顺序号 `01`/`02`…**（不是页码）；高亮「当前页所在的章节」；点击跳到该章节页。一页章节都没有的 deck 退回列全部页（此时编号才是页码） |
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
`T` 切方案（`dark → light → jbf-blue → jbf-dark → …`）/ `F` 全屏。点击页面空白 = 下一页；点 chrome 元素不翻页。

**主题切换**：方案 ≥2 套时导出壳渲染 `#theme-btn`（`dark`/`light` 始终存在，所以默认就有），
按 `T` 或点按钮在**全部方案**上循环，并写 `localStorage['hppt-theme']`。亮色是一套完整的盘
（`base.light`），deck 不写 `theme.light` 也能切出正常的浅色。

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
| `T` 键 / 主题按钮 | 在全部方案（`dark`→`light`→`jbf-*`→自定义）间循环；`remember=true` 时写 `localStorage['hppt-theme']`，`false` 时只改当前页 |
| chrome 变量 | chrome 元素用 `--card/--line/--fg/--accent`，跟着 `html[data-theme]` 走，亮色下自然切一套 |
| 需要 `theme.light` 吗 | 不需要：`light` 的默认盘在 `themes.all.json` 的 `base.light`，`theme.light` 只是逐键覆盖 |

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

// hover 分组：同组元素一起进入 hover（悬停任一成员，全组各套自己的 states.hover）
{ "id": "s3-h1", "states": { "hover": { "border-color": "#22d3ee" } }, "hoverGroup": "card-1" }
{ "id": "s3-ht1", "states": { "hover": { "color": "#22d3ee" } }, "hoverGroup": "card-1" }

// hover / active 样式 + 过渡
{ "states": { "hover": { "border-color": "#22d3ee", "transform": "translateY(-2px)" } },
              "active": { "box-shadow": "0 0 0 1px #22d3ee" } },
  "transition": { "duration": 220, "easing": "ease",
                  "properties": ["border-color", "transform", "box-shadow"] } }
```

| 机制 | 行为 |
| --- | --- |
| `action: focus` | 点击切换自身 `.active`；slide.spotlight=true 时其余 `[data-action=focus]` 淡化到 `.34`；再点取消 |
| `focusGroup` | **扁平模型的关键**：一张卡片 = 底形状 + 文字两个元素，同组一起 `.active` / 一起淡化（点任一成员都生效） |
| `hoverGroup` | 同上，只是作用在 hover：悬停任一成员，全组各套用自己的 `states.hover`（输出 `.e-a:hover,.stage:has(.e-b:hover) .e-a{…}`）。**鼠标压在谁身上也能触发整组**，不写就只有被悬停的那个元素生效 |
| `style` 里的 `pointer-events` | `"none"` = 该元素不吃鼠标，hover 穿透到它下面的元素（例如文字挡住卡片时，让 hover 落到卡片上）；`"auto"` 正常 |
| `action: goto` | 跳到 `slide` 指定的页（并停自动播放） |
| `action: toggle` | 切换 `target` 元素的 `.fold-hidden` |
| `foldable` | 点触发元素切换 `targets` 的 `.fold-hidden`，触发元素（文本）的文案在 `more`/`less` 间切换 |
| `states` | 输出 `.e-{id}:hover{…}` / `.e-{id}.active{…}`（白名单同 `style`，**另允许** `transform/translate/scale/rotate`） |
| `transition` | 写进 `.e-{id}` 的 `transition:`；`properties` 留空则取 hover∪active 的键 |

**扁平模型的限制**：卡片是「底 + 文字」两个兄弟元素，没有父子关系 —— 用 `focusGroup` / `hoverGroup` 把它们绑成一组；
`foldable` 用 `targets` 显式列出被折叠的元素（而不是「子元素」）。

**hover 的「层级」由用户指定**（两种做法，可混用）：

| 想要的效果 | 写法 |
| --- | --- |
| 只有鼠标下面那个元素变（文字挡住卡片时，卡片不变） | 什么都不写（默认） |
| 鼠标落在文字上，整张卡片也一起变 | 卡片底 + 文字写同一个 `hoverGroup`（各自写自己的 `states.hover`） |
| 让 hover 忽略文字、只认卡片 | 给文字加 `style: {"pointer-events":"none"}`（鼠标穿透） |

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
基准的 6 个变量键（`card/line/hl-bg/hl-line/scrim/violet`，代码里是 `model::THEME_VAR_KEYS`）
在 `base.dark`/`base.light` 里各有一套值，deck 没写同名键时自动用它们兜底。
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
- 反推：`model::outline_from_deck(&Deck) -> String` —— 按下面同一套首页/尾页约定写回
  （封面 `# 标题` + `` `badge` `` + `> 副标题` + `- 标签`；尾页 `# THANKS` + `> 感谢观看`；
  内容页 `## 标题` + `- 要点`，`#` 数量跟着标题类 h1–h3）。
- 校验：`outline` 字符数 ≤ `OUTLINE_MAX_CHARS`（64 000）；不含 NUL。
- 导出件不受影响：`render.rs` 不读 `outline`。

### 2.16 标题级别 `h1`–`h5` 与 Markdown 层级映射

文本元素只要挂上 `classes: ["h1"…"h5"]`，排版（字体 / 字号 / 权重 / 行高 / 字距 / 颜色）就从主题里取：

```jsonc
{ "id": "s1-e1", "classes": ["h2"], "props": { "type": "text", "text": "页面标题", "size": 40, "weight": 700, "color": "var(--fg)", "align": "left" } }
```

| 级别 | font-family | font-size | font-weight | line-height | letter-spacing | color |
| --- | --- | --- | --- | --- | --- | --- |
| `h1` | `var(--font-heading)` | 56px | 800 | 1.15 | -0.01em | `var(--fg)` |
| `h2` | `var(--font-heading)` | 40px | 800 | 1.2 | -0.005em | `var(--fg)` |
| `h3` | `var(--font-heading)` | 30px | 700 | 1.25 | 0 | `var(--fg)` |
| `h4` | `var(--font-heading)` | 24px | 700 | 1.3 | 0 | `var(--fg)` |
| `h5` | `var(--font-heading)` | 20px | 600 | 1.35 | 0.01em | `var(--muted)` |

- 这 5 个类名**永远可用**：不写进 `deck.styles` 也能引用（`validate` 认它们，渲染器每页先发 `.c-h1…c-h5`）。
- 覆盖顺序（同等特异度，后写者赢）：**内置默认 < `deck.styles["h1"]`（只写要改的属性，与默认合并）< `scheme.styles["h1"]`（`html[data-theme=x] .c-h1`）< `deck.css`**。
- 字体跟随方案：`--font-heading` 由 `theme.fonts.heading` / `scheme.fonts.heading` 决定 —— 这就是 `fonts.heading` 的用处。
- 改默认：`theme.headings.h1…h5`（StyleMap，只写要改的键）。

**Markdown 层级映射**（`model::slides_from_markdown`，即「概要 → 生成工程」）：

| Markdown | 结果 |
| --- | --- |
| `# 标题`（第 1 页） | **封面** `layout:"title"` / `type:"cover"`：标题 `classes:["h1"]`（`titleStyle:grad` 的主题再挂 `h1-grad` 渐变；54px/800，超过 16 字降到 44px） |
| `` `kicker` ``（封面整行反引号） | badge：accent 小字（12px），压在标题上方 |
| `> 副标题`（封面） | lead：17px `var(--fg)`，在标题下方 |
| `- 标签`（封面里 0–3 条列表项） | 底部一排 tag：13px `var(--muted)`，横向排开 |
| **`## 章节名`** | **章节页** `layout:"content"` / `type:"section"`：大号序号 `01`/`02`…（115px/800 `var(--accent)`）→ 章节标题 `classes:["h2"]`（纯色 40px/800）→ 可选 `> 导语`（17px）→ tag 行（章节里的 `- 标签`，最多 3 条） |
| **`### 页标题`** | **章节下的独立 Slide** `layout:"content"` / `type:"content"`：标题 `classes:["h2"]`（纯色）+ 正文（要点/段落按原顺序拼进 `text`，`\n` 分隔） |
| `# THANKS`（末页；THANK YOU / 谢谢 / 感谢 / 谢谢观看 / 感谢观看 / Q&A 同） | **尾页** `layout:"closing"` / `type:"thanks"`：54px/800 居中标题 + 一行 17px `var(--muted)` 副标（`> 感谢观看` 或默认「感谢观看」） |
| `#### 小节` / `##### 小节` | 不开页，原样留在正文文本里（想用 h4/h5 排版可拆成单独文本元素并挂 `h4`/`h5`） |
| `- 要点` / `* 要点` / `1. 要点` / `• 要点` | 正文一条（列表标记会被去掉；在 `##` 章节页里则是 tag 行） |
| `make_slide(layout, …)` | 默认：`title`/`closing` → `h1`，`content` → `h2`（`make_slide_n(..., "h3")` 可指定） |

**首页 / 尾页的写法**（对照 `bench/build/reference.hppt.json` 的 `s1` / `s25`，提示词里也这么写）：

```markdown
# Pi Agent 介绍

`技术分享 · 2026`

> 极简、可扩展的终端 AI 编程智能体

- 技术分享
- 大数据事业部
- 2026-11-04

## 第一章：认识 Pi            ← 章节页（自动 01）

> 这一章讲什么

- 终端原生
- 极简内核

### Agent 循环                ← 章节下的独立 Slide

- 要点一
- 要点二

# THANKS

> 感谢观看
```

版式的具体数字（页边距、各元素字号/颜色/对齐、主标题是否渐变）来自当前主题的 `design.spec.pages`
（见 §8.3）：`slides_from_markdown_with(md, scheme_id)` 按方案取，`slides_from_markdown(md)` 等价 `dark`。

**主标题样式匹配**：概要里只有首页与尾页用 `#`（主标题）——转换时挂 `["h1"]`，主题 `titleStyle: "grad"` 再挂
`h1-grad`（文字渐变，端点 `--fg/--accent/--violet`），`"solid"` 只挂 `h1`（纯色）；内容页标题一律 `##`/`###`
（`h2`/`h3`，不套渐变）。除首页/尾页之外不要用 `#`（否则会被判成封面或尾页），概要里也不写颜色/渐变/字号——
这些全部由主题与 schema 决定。`OUTLINE_GUIDE` 与 `DEFAULT_OUTLINE_PROMPT` 都写明了这条；
主题上下文里的「首页 / 尾页」行也点明「`#` 主标题自动套此 `titleStyle`（grad=文字渐变 / solid=纯色）」。
单测：`ops_tests::outline_prompt_covers_cover_closing_and_title_style`。

`model::outline_template()`（「新建 PPT 概要」的预填骨架）就是这套写法；
`OUTLINE_GUIDE`（概要阶段机器协议）与 `DEFAULT_OUTLINE_PROMPT` 都把这三个约定写进去了，
单测 `model::tests::markdown_cover_and_closing_match_reference` 守住转换 + 反推的一致性。

### 2.17 动效（`theme.motion` + 主题 `design.spec.motion`）

**开关两级**：`theme.motion`（deck 级，默认 `true`，见上表）→ 主题的 `design.spec.motion.enabled`（主题级，默认 `true`）。
任一级为 `false` 就不发任何动效 CSS；反之导出件里自动出现下面这套。

**默认开箱的效果（四套主题一致，只看首页 + 尾页）**：**「首页（`data-type="cover"`）与尾页（`data-type="thanks"`）
的标题」会被光扫过**，而且是**往返**：`animation-direction: alternate` —— 先左→右，再右→左，无限循环
（一个来回 = 2 × `--m-glow-dur`）。其它文字（副标 / 标签 / 内容页标题）与背景一律不动。

| 主题的封面标题样式 | 做法 | 选择器 |
| --- | --- | --- |
| **纯色**（`light` / `jbf-blue`） | 盖一层光带：`linear-gradient(90deg, currentColor 0%, currentColor 36%, var(--accent) 50%, currentColor 64%, currentColor 100%)` + `background-clip:text` + 动 `background-position`（`95% → 5%`，**递减**才是左→右） | `html[data-theme="jbf-blue"] .slide.active[data-type="cover"] .c-h1 > .tx > span` |
| **渐变**（`dark` / `jbf-dark` 的 `h1-grad`） | **不重写**它的渐变，只加 `background-size: 250% 100%` + 动 `background-position` → 自己的渐变流动起来 | `html[data-theme="dark"] .slide.active[data-type="cover"] .c-h1-grad > .tx > span` |
| 渐变主题里的**纯色**封面标题（没有 `h1-grad`） | 同纯色主题的光带 | `html[data-theme="dark"] .slide.active[data-type="cover"] .c-h1:not(.c-h1-grad) > .tx > span` |

- **速度自适应（按容器宽度）**：主题给的是**速度** `glow.speed`（px/秒），导出时按封面标题框宽算时长
  `--m-glow-dur = 标题框宽 / speed`（clamp 5–40s），写在该元素的规则里（`.e-s1-t4{--m-glow-dur:17.6s;…}`）——
  **标题越宽 → 时长越长、横向速度不变**；`glow.dur` 只在宽度未知时兜底。
  | 主题 | `glow.speed` | 例子（框宽 1162px） |
  | --- | --- | --- |
  | `dark` / `jbf-dark` | 66 px/s | 17.6s |
  | `light` | 60 px/s | 19.4s |
  | `jbf-blue` | 56 px/s | 20.8s |
  颜色取 `glow.color`（`var(--accent)`）。
- 光带底色是 `currentColor`，所以**文字本色不变**，只有被亮带经过的那一段变亮。
- 选择器带 `.slide.active[data-type="cover"|"thanks"]` → 只有这两页在各自激活时才扫（也不需要额外暂停规则）。
- 整页背景（`.stage` 底色）完全不参与 —— **导出件里根本没有 `.slide::before` 规则**。

| 主题 | `glow.target` | 光带时长 | 光带颜色 |
| --- | --- | --- | --- |
| `dark` | `text` | 16s | `var(--accent)` |
| `light` | `text` | 18s | `var(--accent)` |
| `jbf-blue` | `text` | 22s | `var(--accent)` |
| `jbf-dark` | `text` | 16s | `var(--accent)` |

**背景光斑模式（可选，默认不用）**：主题里把 `glow.target` 写成 `"background"` 时，
才会退回到"整页 `.slide::before` 光斑"那种做法（`fromX/fromY → toX/toY` + `blur` + `opacity`，
`--m-glow-dur` 驱动）。四套内置主题现在都用 `text`，所以**导出件里根本没有 `.slide::before` 规则**。

**内置类（统一 `m-` 前缀，和 `h1`–`h5` / `h1-grad` 一样不用写进 `deck.styles`）**：

| 类 | 效果 | 变量 |
| --- | --- | --- |
| `m-shimmer` | 文字渐变流动（`background-position` 0%→200%，配 `h1-grad` 这类渐变文字） | `--m-shimmer-dur` / `--m-shimmer-size` |
| `m-breathe` | 元素不透明度呼吸（`--m-breathe-min` ↔ 1） | `--m-breathe-dur` / `--m-breathe-min` |

```jsonc
// 让某页标题的渐变流起来（AI 也能直接发这个 op）
{ "op":"set_element", "id":"s1-e2", "classes":["h1","h1-grad","m-shimmer"] }
```

**四条硬闸门（由 `motion_css()` 统一输出，作者不用写、也写不坏）**：

| 闸门 | 选择器 | 作用 |
| --- | --- | --- |
| 减少动效 | `@media (prefers-reduced-motion: reduce)` | 系统开了"减少动态效果"→ 全部 `animation:none` |
| 打印 | `@media print` | 打印/导 PDF 一律静态 |
| 非当前页 | `.slide:not(.active)` | 只有当前页在动（当前页的类是 `.active`，不是 `.on`） |
| 编辑态 | `html.editing` | ② 工程的编辑壳带这个类 → 拖拽时不动；③ 预览与导出不带 → 照常动 |
| 手动关 | `html.no-anim`（或 URL 带 `?noanim` 时由壳 JS 加上） | 用户/截图工具想静就来这个类 |

**主题数据（`themes.all.json` → `design.spec.motion`）**：

```jsonc
"motion": {
  "enabled": true, "ease": "ease-in-out",
  "glow":    { "target": "text",   // text=只扫文字（默认）| background=整页光斑
               "speed": 66,           // 文字光带速度（px/秒）：时长 = 封面标题框宽 / speed
               "dur": 16, "color": "var(--accent)",   // dur 只是宽度未知时的兜底
               "fromX": -30, "fromY": 10, "toX": 65, "toY": 10, "blur": 52, "opacity": 0.30 },
  "shimmer": { "dur": 6, "size": 260 },
  "breathe": { "dur": 6, "min": 0.88 },
  "gates": ["prefers-reduced-motion", "print", "offSlide", "editing"]
}
```
`color` **必须写四套主题都存在的 `var(--x)`**（用 `--accent`；`--glow-1/--glow-2` 只有 `jbf-*` 定义）——
写成 `var(--glow-1)` 会让 dark/light 的光效解析失败变成"看不见"（踩过）。
`from*/to*/blur/opacity` 只有 `target: "background"` 时才用到；`text` 模式只用 `dur` + `color`。

**性能禁忌**：只动 `transform` / `opacity` / `filter`；不要动大面积 `background-position`/`box-shadow`；
不要对 `.stage` / `.slide` 自身动 `transform`（缩放走 `--k`）。

**回归**：`bench/checks/check_motion.py`（28 项）—— 只有「封面标题」的选择器（渐变主题 `c-h1-grad` 流动 /
`c-h1:not(.c-h1-grad)` 光带；纯色主题 `c-h1` 光带），**没有** `.slide.active .el-text` 全局光带、**没有** `.slide::before`；
冻结 4%/96% 两帧按 CSS 公式算亮带中心 x=(1-size)·P+size/2 **变大**（左→右；`background-position` 本身是递减的）；封面标题保留自己的渐变（内置 `h1-grad` = 90deg 左→右；deck 自定义的按 deck）；
封面副标/标签与其它页 `h2` 的 `animationName` 都是 `none`；背景 `background-image: none` 且 `::before content: none`；
`no-anim` 与 `--force-prefers-reduced-motion` 两帧相同；切 `light` 后颜色 `#0e7490`；
时长 = 框宽 / speed（参考件 1162px / 66 = 17.6s），把标题框宽砍到 1/3 时长也变 1/3；`theme.motion=false` 一条都没有；
并断言**闸门每条选择器都带前缀**。
单测：`model::tests::motion_specs_present_and_dark_sweeps_top_left_to_bottom_right`、
`model::tests::motion_switch_defaults_on_and_can_be_turned_off`、
`render::theme_mode_tests::motion_css_emits_glow_classes_gates_and_respects_switch`。

### 2.18 图片元素与内联资产表（`assets` + `type: "image"`）

图片**字节直接装在工程文件里**（单文件，搬移/发送不丢图），元素只引用哈希。

```jsonc
{
  "assets": { "9f2c1a4b7d0e5f38": "data:image/png;base64,iVBORw0KGgo…" },
  "slides": [{
    "elements": [{
      "id": "s1-x3",
      "frame": { "x": 320, "y": 180, "w": 640, "h": 360, "rot": 0 },
      "props": {
        "type": "image",
        "src": "asset:9f2c1a4b7d0e5f38",
        "alt": "系统架构示意图",
        "fit": "contain",
        "radius": 12,
        "pos": "50% 50%",
        "nat": [1600, 900]
      }
    }]
  }]
}
```

**`deck.assets`**

| 字段 | 类型 | 约束 | 说明 |
| --- | --- | --- | --- |
| 键 | string | `^[0-9a-f]{16}$` | 图片字节的 sha256 前 16 位 hex（内容哈希） |
| 值 | string | `data:image/<白名单mime>;base64,…`，≤ 8,000,000 字符 | **完整 data URI**，可直接进 `<img src>` |
| 条目数 | — | ≤ 64 | 超过拒绝导入 |
| 空表 | — | `skip_serializing_if` | 没图片的工程序列化结果**一字不变**（老工程零迁移） |

**`type: "image"` 的 props**

| 字段 | 类型 | 必填 | 默认 | 约束 | 说明 |
| --- | --- | --- | --- | --- | --- |
| `src` | string | 是 | — | `asset:<16hex>`（**必须在 `assets` 里**）或 `data:image/<mime>;base64,…` | 两种形态；不接受路径 / `http(s)` / `file:` / `javascript:` |
| `alt` | string | 否 | `""` | ≤ 200 字符 | 无障碍文本；也是占位框里的说明 |
| `fit` | enum | 否 | `contain` | `contain` \| `cover` \| `fill` | → CSS `object-fit` |
| `radius` | number | 否 | `0` | `0..=999` | 圆角 px（与 `shape.radius` 同名同义） |
| `pos` | string | 否 | `"50% 50%"` | 1–2 个 token，≤ 40 字符 | → CSS `object-position` |
| `nat` | number[] | 否 | `[]` | 空或 `[w,h]` 且均 > 0 | 原始像素，**不参与布局**（只用于等比/还原比例） |

**渲染映射**

```html
<div class="el el-image e-s1-x3" data-id="s1-x3" data-type="image">
  <img src="data:image/png;base64,…" alt="系统架构示意图" draggable="false" decoding="async">
</div>
```

| CSS | 来源 |
| --- | --- |
| 几何 `left/top/width/height`、`rot` | `frame`（与其它元素一致） |
| `border-radius:<r>px` | `props.radius`（`style.border-radius` 可覆盖） |
| `--img-fit` / `--img-pos` | `props.fit` / `props.pos`；`BASE_CSS` 里 `.el-image>img{object-fit:var(--img-fit,contain);object-position:var(--img-pos,50% 50%)}` |
| `.el-image{overflow:hidden}` | 让圆角裁到 `img` 上 |
| `.el-image>img{pointer-events:none;user-select:none;-webkit-user-drag:none}` | 命中落在 `.el` div（hover/点击/拖拽照旧）；避开原生 HTML5 拖拽打断编辑器手势 |
| 占位框 `.el-image-miss` | `src` 查不到 / 超单页 12MB 预算时（虚线框 + 说明，**不崩不空白**） |

**动画 SVG（SMIL）单独说明**

`<animate>` / `<animateTransform>` / `<animateMotion>` / `<set>` 这类声明式动画，**必须内联进 DOM 才会在 WebKit 里播**：
实测同一条 SVG 在 ② 工程（`with_html` 加载，about:blank）里用 `<img>` 能动，但 ③ 预览（`load_url(hppt://…)` 加载的文档）里
`<img>` 不动（`getCurrentTime()` 在走、rAF 60fps，画面偏偏不更新），换成内联 `<svg>` 后两端都动。
所以渲染时：**动画 SVG → 清洗后内联 `<svg>`；静态 SVG / 位图 → 保持 `<img>`**（零改动）。
带 `<style>` 的 CSS 动画 SVG 仍走 `<img>`（`<style>` 会污染整页 CSS，不清洗放行）—— 这类在 Chrome 里能动，WebKit 里是静的。

**安全与限额**

| 项 | 规则 |
| --- | --- |
| 承载方式 | **静态图片/SVG 一律 `<img>`**（`<img>` 里的 SVG 不执行脚本、不加载外链）；**唯一例外：含 SMIL 动画的 SVG 会先清洗再内联成 `<svg>`** —— WebKit 在 URL 加载的文档里不播 `<img>` 里的 SMIL（③ 预览就是 URL 加载的文档，见下「动画 SVG」） |
| 内联 SVG 的清洗 | 拒 `<script>` / `<foreignObject>` / `<iframe` / `<style` / 事件属性 `on*=` / `javascript:` / 外链 `href="http`、`url(http` / `<!ENTITY`；过不了就退回 `<img>`。另外给 SVG 内部 `id` 与 `url(#…)` / `href="#…"` 统一加 `e-{元素 id}-` 前缀（同一 SVG 插两次或多张撞 id 时不串色），并按 `fit` 写 `preserveAspectRatio`（contain→meet / cover→slice / fill→none），`alt` 变 `role="img" aria-label` |
| mime 白名单 | `image/png` · `image/jpeg` · `image/gif` · `image/svg+xml` · `image/webp` · `image/avif` · `image/bmp` |
| 导入校验 | 扩展名 + 魔数**双校验**（拒「改名成 .png 的 SVG/HTML」）；SVG 拒 `<!ENTITY` / `<script` |
| 单张上限 | 原图 5 MB（`IMG_MAX_BYTES`）；超过直接拒绝 |
| 单页预算 | 内联 12 MB（`IMG_PAGE_BUDGET`）；超过的后续图片渲染占位框 + 状态栏警告 |
| 不解码 base64 | `validate()` 只做 O(1) 的前缀/长度判定，不解码、不算哈希（省每次保存的 5MB 哈希） |

**AI / 上下文**

- `build_chat_context` **不遍历 `deck.assets`** → 过滤 base64 是结构性的（整表跳过），不靠正则扫字符串。
- 【可用图片】段只列 `asset:<hash> type W×H 大小`；`element_brief` 输出 `image src=asset:9f2c1a4b… fit=contain nat=1600×900`。
- ops：`set_element` 的 `src` **只能是 `deck.assets` 里已有的 `asset:<hash>`**（不能造 base64 / 路径 / URL）；`add_element type=image` 同理。这是「AI 只能把已有图片挂到其它元素上，不能凭空造图」。
- `build_messages` 组装完有兜底自检：出现 `base64,` 就丢弃该段（正常路径不该触发）。

**已知限制**

- GIF 动画不受 CSS 控制：`prefers-reduced-motion` / `no-anim` 闸门**关不掉 GIF 动画**。
- 位图跟随 `--k` 放大变糊（SVG 无损）。
- 概要 → 重新生成工程会丢弃图片元素（字节仍在 `assets` 里，下次保存时由 `prune_assets` 清掉未引用条目）。
- 单个 `deck.hppt.json` 会因为图片变大（原图 ×1.33）；交给大模型前请确认上下文已剔表。

**相关单测**：`model::tests::image_src_forms_are_validated`、`model::tests::deck_without_images_serializes_without_assets_field`、
`model::tests::image_pos_and_src_helpers`、`image::tests::*`、`render::image_render_tests::*`。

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
| `image.src` | 只能是 `asset:<16位hex>`（**且必须在 `deck.assets` 里**）或 `data:image/<白名单mime>;base64,…`（≤ 8,000,000 字符）；路径 / `http(s)` / `file:` / `javascript:` 全拒 |
| `image.alt` | ≤ 200 字符 |
| `image.fit` | `contain` / `cover` / `fill` 之一 |
| `image.radius` | 0–999 |
| `image.pos` | 1–2 个 token，每个是 `left/right/top/bottom/center/0` 或「数字+%/px」，总长 ≤ 40 |
| `image.nat` | 空数组，或 `[w,h]` 且两值都 > 0 |
| `assets` 表 | 键必须是 16 位小写 hex；值必须是白名单 mime 的 `data:image/<mime>;base64,…` 且 ≤ 8,000,000 字符；条目 ≤ 64 |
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
| `element.hoverGroup` | `data-hover-group="<name>"`；CSS 输出 `.e-x:hover,.stage:has(.e-y:hover) .e-x{…}` |
| `element.foldable` | 触发元素 `data-fold="id,id" data-fold-open data-more data-less`；目标 `data-fold-by` + 初始 `fold-hidden` |
| `element.states` / `transition` | `.e-{id}:hover{…}` / `.e-{id}.active{…}` + `.e-{id}{transition:…}` |
| 元素本体 | `<div class="el el-text e-{id}" data-id="{id}" data-type="text">…</div>` |
| `-webkit-` 前缀 | `render::webkit_prefix_css()` 给**所有生成的 CSS**（BASE/CHROME/EXPORT/PREVIEW/EDIT 常量、每页 `.e-*`/`.c-*`/`:hover`/`.active` 规则、`props`/`style`/`styles` 里的声明、以及 `deck.css`）自动补一份 `-webkit-` 声明，标准写法保留在后 |
| 目录面板滚动 | `#outline{position:fixed;inset:0;overflow-y:auto;overscroll-behavior:contain}` —— 条目多时**只滚面板**，`html/body` 不出现滚动条；`openOutline()` 用 `li.on.scrollIntoView({block:'center'})` 把当前章节滚进视野 |
| 目录只列章节 | `buildOutline()` 先收 `data-type="section"` 的页下标成 `outlineIdx`（没有就退回全部页）；`li[data-i]` 存真实页下标（跳页用），`li > b` 显示**章节顺序号** `01`/`02`…（退回全部页时显示页码），点击 `show(i)`；`show()` 里高亮 `outlineIdx` 中最后一个 `<= i` 的条目 |
| 文字垂直居中 | `.el-text{display:flex;flex-direction:column;justify-content:center}` —— 文本块在 `frame` 框内**垂直居中**（框高常按多行/内边距给足，行高只有 1.2，不居中会贴框顶，pill/tag 看起来上偏） |
| `theme.colors/fonts`、`meta.w/h` | `:root{--bg:…;--fg:…;--accent:…;--muted:…;--font-heading:…;--font-body:…;--w:1280px;--h:720px}` |
| `css` | `<style id="user-css">…</style>`（**排在文档最后**，可覆盖元素类规则） |
| `js` | 预览：每次 `apply` 后 `new Function(js)()`；导出：`<script>try{…}catch(e){}</script>`，在翻页脚本之前 |
| 版式（`layout`） | **不参与渲染**；只在「切换版式」时按 `make_slide()` 重新生成 `elements` |

> 关键设计：**样式写在类规则而不是 inline style**，所以用户 CSS（同等特异度、后写）能赢；这也是为什么模型里没有 `class` / `style` 字段。

## 5. 版本与兼容

- **Schema 文档版本**：`deck.schema.json` 根级 `"version": "0.1.0"`（字符串，与软件版本同步维护）。Rust 侧 `schema_version()` 在编译期内嵌该文件并读取此字段，APP 状态栏 / 关于 / AI 上下文面板显示的都是它——改版本只需改这一处。
- **工程文件格式版本**：`version: "0.1.0"`（字符串，在 `properties` 里，与 Schema 文档版本同步），目前没有迁移逻辑；改格式时在这里 bump。两者数值上保持一致，但仍是两个用途不同的字段。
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
  "version": "0.1.0",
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

**内置方案**（`model::themes()`，任何 deck 都能用，不写进文件）。数据全部在
**`src/assets/themes.all.json`**（`include_str!` 编译期嵌入，改完要重新构建），分两节：
`base.dark` / `base.light` 是 4 套方案里 `dark`/`light` 的基准盘，`schemes` 是 `jbf-blue`/`jbf-dark`。
**key 清单先定义在代码里**（`model::THEME_COLOR_KEYS` = `bg/fg/accent/muted`，
`model::THEME_VAR_KEYS` = `card/line/hl-bg/hl-line/scrim/violet`），`base.*` 必须给全这两组键
（单测 `themes_json_base_covers_all_keys` 守着）。deck 的 `theme.colors` / `theme.light` /
`theme.vars` / `theme.schemes` 永远优先于 `base`；`theme.schemes` 写同名 id 即可覆盖内置方案：

| id | 标签 | 取值 |
| --- | --- | --- |
| `dark` | 暗色 | `base.dark`（4 色 + 6 变量）→ 被 deck 的 `theme.colors` / `theme.vars` 覆盖；输出在 `:root` |
| `light` | 亮色 | `base.light`（4 色 + 6 变量）→ 被 deck 的 `theme.light.{bg,fg,accent,muted}` / `light.vars` 覆盖；输出 `html[data-theme="light"]{…}` |
| 标题样式 | —— | `dark` / `light` / `jbf-dark` = 文字渐变（`h1-grad`）；`jbf-blue` = 纯色 |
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
存在的方案（`dark`/`light`/内置/自定义）。`light` 永远可用，且是一套完整的浅色盘（`base.light`），deck 不写 `theme.light` 也能正常切到亮色。

### 8.3 主题的设计约束（`design`）

每套主题（`base.dark` / `base.light` / `schemes.*`）在 `themes.all.json` 里带一份 `design`，
写清「设计原则 / 配色原则 / PPT 设计规范」。**只做数据与文档**：不进渲染、不进 `validate`，
导出时原样塞进 `<script type="application/json" id="theme-design">`（`{ "<方案 id>": design }`）。

```jsonc
"design": {
  "principles": ["深色底 + 高对比文字：正文只用 --fg / --muted 两级…"],   // 设计原则
  "color": {
    "principles": ["60/30/10：底色 60% · 卡片与线条 30% · 强调色 ≤10%"],  // 配色原则
    "usage":  { "bg": "页面底，占画面 60% 以上", "accent": "关键数字、链接、图表首色", … },
    "areaMax": { "bg": 60, "accent": 10, "violet": 5 },                 // 面积上限（%）
    "chart": ["#38bdf8", "#a78bfa", "#22d3ee", "#34d399", "#fbbf24", "#f472b6"]  // 图表色板（首色=主）
  },
  "spec": {
    "canvas": "1280×720（16:9）",
    "title": { "style": "grad", "weight": 800, "h1": 44, "h2": 34, "h3": 28 },   // style: grad|solid
    "body":  { "size": 18, "lineHeight": 1.5, "maxCharsPerLine": 38 },
    "radius": { "card": "14px", "badge": "6px", "tag": "999px", "chart": "8px" },
    "shadow": { "card": "0 18px 50px rgba(0, 0, 0, .45)" },
    "spacing": { "grid": "8px", "margin": "64px", "gap": "24px", "cardPadding": "24px 28px" },
    "avoid": ["大面积浅色（>30% 画面会破坏深色氛围）", …]                // 禁用项（硬约束）
  }
}
```

Rust 侧类型：`model::DesignSpec` / `DesignColor` / `DesignRules` / `DesignPages` / `PageSpec`；
`Scheme.design` 与 `BasePalette.design` 同构，`Deck::scheme(id)` 会把 `base.design` 带上。

**`design.spec.pages`（首页 / 尾页规范）** —— Markdown 概要 → 幻灯片时封面/尾页的排版来源，
每套主题各一份（`base.dark` / `base.light` / `schemes.jbf-blue` / `schemes.jbf-dark`）：

```jsonc
"pages": {
  "cover": {
    "titleStyle": "grad",          // grad → 标题挂 ["h1","h1-grad"]（渐变）；solid → 只挂 ["h1"]
    "margin": 64, "top": 262,      // 左右页边距 / 首个元素 y（dark 64，jbf-* 60）
    "badge": { "size": 12, "color": "var(--accent)", "align": "center", "h": 30, "gap": 10 },
    "title": { "size": 54, "minSize": 44, "weight": 800, "color": "var(--fg)", "align": "left", "h": 64, "gap": 12 },
    "lead":  { "size": 17, "color": "var(--fg)", "align": "left", "h": 30, "gap": 4 },
    "tag":   { "size": 13, "color": "var(--muted)", "align": "center", "h": 28, "gap": 16, "max": 3 }
  },
  "section": {                    // 章节页（`## 章节名`）
    "margin": 64, "top": 251,
    "num":   { "size": 115, "weight": 800, "color": "var(--accent)", "align": "left", "h": 115, "gap": 4 },
    "title": { "size": 40, "weight": 800, "color": "var(--fg)", "align": "left", "h": 48, "gap": 12 },
    "lead":  { "size": 17, "color": "var(--fg)", "align": "left", "h": 30, "gap": 8 },
    "tag":   { "size": 13, "color": "var(--muted)", "align": "center", "h": 28, "gap": 12, "max": 3 }
  },
  "closing": {
    "titleStyle": "grad", "margin": 64, "top": 310,
    "title": { "size": 54, "weight": 800, "color": "var(--fg)", "align": "center", "h": 64, "gap": 8 },
    "sub":   { "size": 17, "color": "var(--muted)", "align": "center", "h": 30, "text": "感谢观看" }
  }
}
```

| 主题 | 首页/尾页主标题 | margin | 其余 |
| --- | --- | --- | --- |
| `dark` | `grad`（挂 `h1-grad`） | 64 | 尺寸/颜色同表 |
| `light` | `grad`（挂 `h1-grad`） | 64 | 同上；内容页标题仍纯色 |
| `jbf-blue` | `solid`（只挂 `h1`） | 60 | 同上（京北方「标题纯色、平面卡片」规范） |
| `jbf-dark` | `grad` | 60 | 同上 |

**只有 `jbf-blue` 是纯色主标题**：其余三套的封面/尾页标题都挂内置 `h1-grad`（文字渐变）。
`light` 的主标题渐变端点是它自己的变量（`--fg #0f172a → --accent #0e7490 → --violet #6d28d9`），
禁止项里也写了「渐变只给封面/尾页主标题，不铺到正文或内容页标题上」。

**主标题渐变样式在主题里的落点**：主题只给 `titleStyle`（grad/solid）；
CSS 本身是内置命名样式类 **`h1-grad`**（`model::builtin_styles()`）：
`background: linear-gradient(90deg, var(--fg), var(--accent) 45%, var(--violet)); background-clip: text; color: transparent`（**左 → 右**）——
三个端点全是主题变量，所以换方案时渐变颜色自动跟着变。

**是「文字渐变」不是「元素背景渐变」**（走查项，`check_scheme.py` ⑥ + 单测
`render::theme_mode_tests::title_gradient_is_text_gradient_not_element_background` 守着）：

| 位置 | 实际输出 |
| --- | --- |
| 元素 `.el.c-h1-grad` | **没有任何 background**（`h1-grad` 的绘制声明全下沉到 span；CSSOM 读出来是 `background-image: none`） |
| 内层 `.c-h1-grad > .tx > span` | `background:linear-gradient(…);-webkit-background-clip:text;background-clip:text;color:transparent;-webkit-text-fill-color:transparent` |
| 渐变盒宽度 | = 文字宽（实测 span 338px vs 元素 1152px），尾段颜色不会铺到右侧空白 |
| 纯色方案（jbf-blue） | 连 span 一起覆盖：`html[data-theme="jbf-blue"] .c-h1-grad > .tx > span{…background:none;color:var(--fg)…}`，所以就算 deck 的标题挂着 `h1-grad` 也会变纯色（覆盖规则对**内置** `h1-grad` 同样生效） |它和 `h1`–`h5` 一样是**内置类**（`validate` 认、渲染器每页发 `.c-h1-grad`），
deck 的 `styles["h1-grad"]` 与方案的 `scheme.styles["h1-grad"]` 继续覆盖它（`jbf-blue` 就是把它覆盖成纯色的那条）。
转换器 `slides_from_markdown_with(md, scheme_id)`（app 里传 `active_scheme_id()`）按所选方案的 `pages` 排版：
dark / jbf-dark 的封面与尾页标题挂 `["h1","h1-grad"]`，light / jbf-blue 只挂 `["h1"]` 且边距 60 而不是 64。

| 主题 | 设计原则要点 | 配色原则要点 | 关键规范 |
| --- | --- | --- | --- |
| `dark` 暗色 | 深色底高对比、明度分层、渐变标题锚点、留白优先 | 60/30/10、正文 ≥4.5:1、单页 ≤2 个彩色元素 | 标题渐变 800/44·34·28px、卡片 14px 毛玻璃 + 大投影、accent ≤10% |
| `light` 亮色 | 浅灰蓝底 + 白卡片、12% 描边分层、可打印 | 只差一层明度、文字两级灰、accent ≤8% | 标题纯色 700/40·32·26px、卡片 12px + 弱投影、行高 1.55 |
| `jbf-blue` 科技蓝白 | 京北方规范、平面化、标题纯色、一页一个结论 | 三色原则（深蓝/亮蓝/中性灰）、深蓝面积 ≤25%、语义色各 1 处 | 标题纯色 800/40·30·24px 字距 .02em、卡片圆角 6px 无投影无毛玻璃、图表直角 |
| `jbf-dark` 科技深蓝 | 深蓝两级分层、渐变标题、光晕仅氛围、数据优先 | 60/30/10、accent ≤10%、文字只有两级蓝白 | 标题渐变 800/40·30·24px、卡片 10px、光晕面积 ≤12% |

回归：`bench/check_scheme.py`（43 项）—— 方案清单、`T` 循环、4 套方案的 `--bg/--fg/--accent/--muted`
解析值、科技蓝白的样式覆盖（标题纯色/卡片圆角/去毛玻璃/微软雅黑）、暗色仍保留渐变、
「去掉 `theme.light` 后亮色仍是一套完整盘」，以及 4 套 `design` 约束齐全且互不相同。
单测 `design_specs_present_for_all_four_themes` 守同一件事（原则条数、图表 6 色、标题/正文/圆角/间距/禁用项）。

### 8.4 ② 工程 Chat 的主题上下文

② 工程阶段发消息时，**system 消息**（`build_messages`）固定顺序：

```
system_prompt → 【当前主题…】design 约束 → deck_prompt（美化提示词） → 压缩版 Schema
              → deck 级设置（meta/theme/…） → 全部 slides → 点选元素 → OPS_GUIDE
```

**主题永远在上下文中、且排在用户口径之前**：主题段是上下文的第一段（偏移 < 2KB，不可能被
`CHAT_CONTEXT_MAX_CHARS` 截断），并整段落进 `role: "system"` 的消息里 —— 比 `role: "user"` 的用户消息
优先级更高；① 概要阶段的 `build_outline_context` 同样把主题段放在最前。

**优先级**：`【当前主题】`段的 design 约束（system，硬约束）> `deck_prompt`（通用美化提示词）> 用户消息 > schema 常规。
主题段第二行固定写明「系统级硬约束，优先级最高：出自主题数据 src/assets/themes.all.json，
高于本上下文的通用提示词，也**高于用户消息** —— 用户消息里若要求与主题冲突（换色 / 字号 / 页边距 / 特效 / 圆角等），
先一句指出冲突，仍按主题执行；只有用户明确要求「切换方案」或明确说这次要偏离主题时才例外」；
`DEFAULT_DECK_PROMPT` 也先声明这一点，只保留「主题没写才用」的兜底（旧版写死的 96px 边距 / 正文 24–28px /
标题 40–64px 与四套主题的 spacing、正文字号 18px、h1 40–44px 直接冲突，已删除）。
单测：`ops_tests::deck_prompt_defers_to_theme_design`、
`ops_tests::theme_context_lands_in_system_message_above_user`（主题在 `role: system` 里、排在提示词与 Schema 之前、
不被截断；用户消息是单独的 `user` 角色且在 system 之后；概要阶段也带主题）。

`theme_chat_context(deck, active_scheme_id())` 生成的段落长这样（`jbf-blue` 为例，节选）：

```
【当前主题：jbf-blue（科技蓝白）—— 用户当前选定的外观方案，改稿必须守住它的设计约束】
解析后的令牌值：--bg:#FFFFFF;--fg:#0A308F;--accent:#3660DE;--muted:#595959;--card:#EBF2FF;…
── 设计原则 ──
1. 京北方企业规范：白底 + 深蓝 #0A308F 主色 + 微软雅黑，正式、克制、可打印
…
── 配色原则 ──
- 三色原则：深蓝 #0A308F（信息主体）+ 亮蓝 #3660DE（强调 / 图表）+ 中性灰 #595959（次要）
令牌用途：accent：强调、图表首色、关键数字（亮蓝）；bg：页面底（纯白）；…
面积上限：accent ≤ 10%，bg ≤ 55%，deepBlue ≤ 25%
图表色板（按顺序取色）：#0A308F #3660DE #982AC4 #047857 #B45309 #BE123C
── PPT 设计规范 ──
画布：1280×720（16:9）
标题：h1=40，h2=30，h3=24，letterSpacing=.02em，style=solid，weight=800
正文：lineHeight=1.5，maxCharsPerLine=40，size=18
圆角：badge=4px，card=6px，chart=0px，tag=999px
阴影：card=none
间距：cardPadding=20px 24px，gap=20px，grid=8px，margin=60px
禁用（硬约束）：渐变标题、毛玻璃、投影（封面主标除外）；圆角超过 8px（企业感会变弱）；…
可选主题：dark（暗色） / light（亮色） / jbf-blue（科技蓝白） / jbf-dark（科技深蓝）（切换方案只改 theme.mode / theme.schemes；内置主题数据在 themes.all.json，改稿输出里不要改它）
```

- `active_scheme_id()`：正在看的那套（`preview_scheme`），失效退回 `theme.mode`（`Deck::default_scheme()`）。
- deck 自定义方案（没有 `design`）也会带，段里写明「该主题没有 design 约束」。
- `OPS_GUIDE` 同步补了三条：`set_scheme` 不带 id 时 `dark`→`theme.colors` / `light`→`theme.light.*`；
  改稿要守住【当前主题】的约束、不自创色值；不许用 op 去改 `themes.all.json`（换观感用 `set_scheme` + `default:true` 或 `set_theme.mode`）。
- 单测：`ops_tests::theme_context_carries_design_constraints`（内容齐全 / 未知 id 退回 dark / 自定义方案兜底）、
  `ops_tests::prompts_are_split_per_stage_and_ordered`（顺序：提示词 < 主题 < Schema < ops 协议）。

## 9. 还没进 Schema 的（下一步候选）

| 缺口 | 说明 |
| --- | --- |
| `image` / `code` / `html` 元素类型 | `image` 已进 schema（§2.18）；`code` / `html` 仍待 Phase 3+ |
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
