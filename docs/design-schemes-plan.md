# 设计方案（Design Schemes）规划

> 目标：在「主题」之外，做**多套可切换的观感方案** —— 配色（文字 / 模块背景 / chrome）、标题样式、
> 组件外观（圆角/边框/阴影/毛玻璃）、版式与位置（标题位置、模块排布）。切换方式和现在的 `T` 切主题一致：
> 一键切、导出件里也能切、记住用户的选择。

---

## 1. 先定术语（避免和现有 `theme` 打架）

| 词 | 现状 | 规划后 |
| --- | --- | --- |
| `theme` | 单一主题：`colors`(bg/fg/accent/muted) + `fonts` + `vars` + `light` 覆盖 + `mode` + `remember` | 保留为「**基准方案**」，字段全兼容 |
| `scheme`（新） | — | 一套**方案**：在基准之上覆盖颜色 / 字体 / 命名样式 / 元素几何 |
| `theme.mode` | `dark` \| `light` | **方案 id**（`dark` / `light` 是两个内置方案，仍然合法） |
| `theme.light` | 明亮主题的颜色覆盖 | 兼容保留；载入时若 `schemes` 里没有 `light`，就把它合成为 `schemes.light` |

命名空间：`scheme` 的 CSS 全部挂在 `html[data-theme="<id>"]` 下，和今天的 `html[data-theme="light"]` 完全同一机制
（所以 `#theme-btn` / `T` 键 / localStorage 防闪脚本都不用重写，只是切换的取值从 2 个变成 N 个）。

**id 规则**：`^[a-z0-9][a-z0-9-]*$`，`dark` / `light` 为内置保留（可覆盖字段，不可改名/删除）。

---

## 2. 三层覆盖（按「好做 → 难做」排，每层独立可用）

三层都是**纯 CSS**，不动元素数据本体 —— 这是本方案的关键决定：
现有的元素几何已经是一条条 CSS 规则（`.e-s1-t4{left:…;top:…}`），所以只要给方案选择器加更高的特异性
（`html[data-theme="ink"] .e-s1-t4{…}`），就能实现「同一份 deck、多套观感」，切换是**零重排**的瞬时切换。

### L1 配色（Palette）

```jsonc
"schemes": {
  "ink": {
    "label": "墨韵",
    "colors": { "bg": "#f7f5ef", "fg": "#1b1b1b", "accent": "#b45309", "muted": "#6b7280" },
    "fonts":  { "heading": "\"Songti SC\", serif", "body": "system-ui, sans-serif" },
    "vars":   { "card": "rgba(0,0,0,.04)", "line": "rgba(0,0,0,.10)",
                "shadow": "0 10px 30px rgba(0,0,0,.12)", "violet": "#7c3aed" }
  }
}
```

输出：

```css
html[data-theme="ink"]{--bg:#f7f5ef;--fg:#1b1b1b;--accent:#b45309;--muted:#6b7280;
  --font-heading:"Songti SC", serif;--font-body:system-ui, sans-serif;
  --card:rgba(0,0,0,.04);--line:rgba(0,0,0,.10);…}
```

覆盖面：正文字色/强调色、模块背景（`--card`/`--card-solid`/`--line`/`--shadow`/`--glow-*`）、
chrome（本来就是复用内容变量的，自动跟随）、渐变文字（`--violet`）。

**工作量小、收益最大**：现有 20 多个 CSS 变量已经是完备的调色接口，几乎没有渲染层改动。

### L2 组件样式（Style overrides）

覆盖 `deck.styles`（命名样式类），实现「标题样式」「卡片外观」这类**结构性观感**变化：

```jsonc
  "ink": {
    "styles": {
      "h1-grad": { "background": "none", "color": "var(--fg)",
                   "-webkit-text-fill-color": "currentColor" },   // 渐变标题 → 纯色标题
      "h1":      { "font-weight": "900", "letter-spacing": ".02em" },
      "card":    { "border-radius": "4px", "border": "1px solid var(--fg)",
                   "box-shadow": "6px 6px 0 var(--fg)", "backdrop-filter": "none" },  // 硬阴影「墨线卡」
      "badge":   { "border-radius": "4px" }, "tag": { "border-style": "dashed" }
    }
  }
```

输出（**必须带方案选择器**，特异度 (0,2,x) 压过 `.c-card`）：

```css
html[data-theme="ink"] .c-card{border-radius:4px;border:1px solid var(--fg);…}
html[data-theme="ink"] .c-h1-grad > .tx > span{background:none;color:var(--fg);
  -webkit-text-fill-color:currentColor}
```

注意点：
- 渐变文字类要允许方案把它「关掉」：`-webkit-text-fill-color: currentColor` 是必需的一环（否则文字透明看不见）。
  可以在 `styles` 里直接写，无需特例。
- 方案覆盖走的是同一个 `webkit_prefix_css()`（按声明块重写，选择器随便写）→ 前缀自动补齐。
- 内置 4 个「标题样式预设」可以直接用 L2 表达，不用新机制：
  `渐变`（现状）/ `纯色` / `描边`（`-webkit-text-stroke:1px var(--accent)` + 透明填充）/ `色块`（`background:var(--accent);color:var(--bg)`）。

### L3 版式与位置（Geometry overrides）

两种做法，建议**先 A 后 B**：

**A. 逐元素偏移（推荐先做）**：方案里写要改的元素 frame 字段，只存 delta：

```jsonc
  "ink": {
    "frames": {
      "s1-t4": { "y": 330 },            // 主标题下移 20
      "s1-t5": { "y": 408, "x": 96 },
      "s3-s4": { "w": 900, "x": 190 }   // 目录条目变窄：左右留白更大
    }
  }
```

输出：`html[data-theme="ink"] .e-s1-t4{top:330px}`（只写改了的字段，其余沿用 `.e-*`）。
- 坐标系 = 画布坐标（1280×720）。**切 4:3 时要跟着 `set_canvas` 同倍缩放**（和元素 frame 一样的处理）——
  建议在 `Deck::set_canvas` 里把 `schemes[*].frames` 一起缩放，否则切比例后方案位置会跑偏。
- 体积：只存 delta，且大多数方案只需要覆盖 3–8 个元素（标题、副标题、目录区），可控。
- 编辑方式：复用现有拖拽 —— 加一个「**把当前布局存入方案**」按钮，把被拖过的元素 frame 记成该方案的覆盖。

**B. 版式模板（后续再做）**：`slide.layout` 已经是一套「重建元素」的机制（`make_slide`）。
可以给方案加 `layoutPack`，按 `slide.type`（cover/section/toc/content/thanks）整套重排。
成本高（要维护 N 套模板 × 5 种页型），收益是能实现「标题居中 vs 左对齐」这种彻底的版式差异。
**只有在 A 不够用时才做**。

---

## 3. 切换机制（复用现有 `data-theme` 链路）

| 环节 | 现状 | 规划 |
| --- | --- | --- |
| 初始值 | `<html data-theme="dark">` 由 `theme.mode` 写死 | 同，但 `mode` 可以是任意 scheme id |
| 防闪 | `<head>` 内联脚本：`data-theme = localStorage ?? mode` | 不变（存的值可能是新的 scheme id） |
| 切换 | `T` 键、`#theme-btn`，在 dark↔light 之间 | `T` **循环**所有方案；`#theme-btn` 点击下一个；`1…9` 直选（可选） |
| 记住 | `theme.remember` → `localStorage['hppt-theme']` | 不变 |
| 主题按钮图标 | `☀` / `☾` 二态 | 改成「下一个方案的图标」或显示当前方案首字（`墨`/`夜`），hover tooltip 给名字 |
| 编辑器 | 视图菜单只有「暗色主题/亮色主题」+ 放映 tab 的 暗/亮/记住 | 视图菜单改成「外观方案」子菜单（列全部 scheme + 勾选当前）；放映 tab 改成按钮组 + 「新建/复制/重命名/删除」 |

**打印**：`@media print` 下强制用 `theme.mode`（默认方案），避免打印出用户的临时选择。

---

## 4. Schema 改动（向后兼容）

```jsonc
"theme": {
  "colors": {…}, "fonts": {…}, "vars": {…},
  "light": {…},              // 兼容保留（等价于 schemes.light 的颜色部分）
  "mode": "dark",            // 现在 = 方案 id
  "remember": true,
  "schemes": {               // 新增（可选）
    "ink": {
      "label": "墨韵",
      "base": "light",       // 可选：chrome 派生基准（dark|light），默认 dark
      "colors": {…}, "fonts": {…}, "vars": {…},
      "styles": { "h1-grad": {…}, "card": {…} },
      "frames": { "s1-t4": { "y": 330 } }
    }
  }
}
```

- **`version` 仍是 1**：全是可选新增字段，未知字段被 serde 忽略 → 旧版本读新文件不炸（但会丢方案）。
- **合成规则（载入时）**：
  - `theme.light` 非空且 `schemes` 无 `light` → 自动生成 `schemes.light`（`base:"light"`，颜色取 light）。
  - `schemes.dark` 缺省 = 基准（`theme.colors/fonts/vars`），不需要显式写。
  - `mode` 指向不存在的 scheme → 校验报错（`validate()` 加一条）。
- **`docs/deck.schema.json`** 同步加 `theme.schemes` 的 schema（`additionalProperties: {…}`，id 用 patternProperties 约束）。

---

## 5. 渲染层改动（`render.rs`）

| 位置 | 改动 |
| --- | --- |
| `theme_css()` | 输出基准 `:root`；再对每个 scheme 输出 `html[data-theme="<id>"]{…}`（颜色/字体/vars/派生色板） |
| `slide_html()` | 在每个 scheme 后追加：`html[data-theme="<id>"] .c-{name}{…}`（styles 覆盖）、`html[data-theme="<id>"] .e-{id}{…}`（frames 覆盖）。**只需在含该 class / 该元素的那一页**输出 |
| `webkit_prefix_css()` | 无需改（按声明块重写，选择器不参与） |
| `transition_css()` / `CHROME_CSS` | 不变（chrome 走变量，自动跟随） |
| 导出壳 JS | `theme_next()` 改成遍历 `SCHEMES`（`var SCHEMES=["dark","light","ink"]`，由 `theme_css` 侧一起产出）；`#theme-btn` 图标/提示按当前方案 |
| 预览壳 | 同上（`__ide` 里新增 `setScheme(id)`；编辑器切方案不必整页重载） |
| `Deck::set_canvas()` | 一起缩放 `schemes[*].frames` |

**校验（`validate()`）新增**：
- scheme id 合法且不与保留冲突；`label` 非空（可缺省 → 用 id）
- `colors/fonts/vars` 的值合法性（复用现有 `valid_color`）
- `frames`：元素 id 必须存在于 deck（或该页）；数值范围（0..画布尺寸×2）；不允许改 `rot`？（建议允许）
- `styles`：key 必须是**已存在的命名样式**（或允许新增？→ 建议允许新增，等价于「方案专属样式」）

---

## 6. 编辑器 UI 规划

**P1（切换）**
- 视图菜单：`外观方案 ▸` 子菜单，列出全部 scheme（勾选当前）+ 分隔符 + `下一个方案 ⇧⌘T`
- 放映 tab：「外观方案」按钮组（同 chrome 开关的样式），点一下切一次并即时在预览里生效
- 状态栏 / 标题栏显示当前方案名（`25 页 · 第 1 页 · 方案：墨韵`）

**P2（编辑方案）**
- 放映 tab / 新「方案」标签：
  - 方案下拉 + `新建（复制当前）` / `重命名` / `删除`
  - 4 个颜色 token（bg/fg/accent/muted）+ 常用 vars（card/line/shadow/violet）的颜色选择器
  - 字体：heading/body 两个下拉（系统字体候选 + 自定义输入）
  - 标题样式：4 个预设按钮（渐变/纯色/描边/色块）→ 直接写 `styles["h1-grad"]`
- 「把当前布局存入方案」按钮（记录被拖过的元素 → `frames`）
- 「重置本方案」清空 styles/frames 覆盖

**P3（浏览体验）**
- `T` 循环、`1..9` 直选、`#theme-btn` 提示当前方案名
- 导出对话框里选「默认方案」（写回 `theme.mode`）

---

## 7. 分阶段落地（建议顺序）

| 阶段 | 内容 | 验收 | 预估 |
| --- | --- | --- | --- |
| **P1** | schema `theme.schemes`（colors/fonts/vars）+ 渲染 + `light` 合成 + 视图菜单/放映 tab 切换 + `T` 循环 + 记住 | 新增 `check_scheme.py`：2 个方案 × (var 解析 / 元素计算色 / 切换后 data-theme / localStorage 记住)；`check_theme.py`、`compare*`、`check_chrome` 全部不回归 | 半天 |
| **P2** | `schemes[*].styles` 覆盖 + 4 个标题样式预设 + 方案编辑面板（颜色/字体/预设） | `check_scheme.py` 加「标题样式切换后 computed style 变了、渐变关掉后文字不透明」；`bench` 全绿 | 半天～1 天 |
| **P3** | `schemes[*].frames` 位置覆盖 + 「把当前布局存入方案」+ `set_canvas` 同步缩放 | 加断言：切方案后元素 rect 变化且不越界；切 4:3 后覆盖值同倍缩放 | 1 天 |
| **P4** | 版式模板包 `layoutPack`（若 P3 不够用） | 逐页还原度对比 | 视需求 |

---

## 8. 风险与取舍

1. **方案爆炸 vs 叠加**：方案是**平级列表**，不做「方案 × dark/light」笛卡尔积。需要浅色派生就在方案里写 `base:"light"`（只影响 chrome 兜底色板），颜色自己写全。
2. **`--webkit` 前缀器**：不用改 —— 它按声明块重写，`html[data-theme="x"] .c-card{…}` 一样处理。
3. **渐变文字被关掉时的「隐形」坑**：方案覆盖必须同时写 `color` 和 `-webkit-text-fill-color: currentColor`，否则文字透明看不见 → 校验层加提醒（`styles` 里出现 `background-clip:text` 的类被覆盖 `background` 但没写 `-webkit-text-fill-color` 时给 warning）。
4. **`frames` 覆盖的坐标系**：画布坐标 + `set_canvas` 同倍缩放；不要存百分比（会和缩放系数打架）。
5. **导出体积**：每方案约 0.3–0.8 KB（颜色 vars + 几条 class 覆盖）；`frames` 每个元素 ~30 B。5 个方案 ≈ 3–5 KB，可接受。
6. **打印/PDF**：强制默认方案（`@media print` 里 `html{--…}` 回落到 `:root` 值或直接 `[data-theme]{…}` 覆盖），避免带出用户临时选的方案。
7. **迁移**：`theme.light` 保留读取（合成 scheme），新写的文件不再产生 `theme.light`？——建议**双向兼容**：写了 `schemes.light` 就不再写 `light`；读到 `light` 且无 `schemes.light` 就合成。

---

## 9. 待你拍板的 3 个点

1. **方案数量与来源**：先做 2–3 套内置方案（如 `墨韵 light` / `夜蓝 dark`）作为模板，还是先只做「机制 + 用户自己建」？
2. **L3 位置覆盖的形式**：走 A（逐元素 delta，简单直接）还是直接上 B（整套版式模板，工作量大但能真正改「布局」）？
3. **编辑器里切方案是否改默认**：切一下就写回 `theme.mode`（导出件默认跟着变）还是只当**查看态**（要显式点「设为默认」）？
