# 参考 schema：把示例幻灯片 1:1 还原成我们的 deck JSON

> 这份文档对应 **`bench/build/reference.hppt.json`** —— 参考样例（`示例-交互式幻灯片.html`，25 页 / 49.8 KB）
> 用本项目的 schema 还原出来的工程文件。它既是「逐页对照」的证据，也是 **schema 的活样例**。
>
> 还原过程中发现 schema 表达不了的，已经补进 schema（见 §3）。

## 1. 怎么复现

```bash
python3 bench/extract/extract_reference.py /tmp/ref-slide.html   # 参考 HTML → bench/build/reference.json（25 页结构+文本）
python3 bench/decks/build_reference_deck.py                    # reference.json → reference.hppt.json（生成 324 个元素）
cd src && cargo run --bin hppt-export -- ../bench/build/reference.hppt.json ../bench/build/reference.export.html && cd ..
python3 bench/checks/compare_pages.py                           # 逐页：文本覆盖 + 像素差异 + 并排对照图 → bench/reports/report-pages.md
```

## 2. 逐页还原结果

| 指标 | 结果 |
| --- | --- |
| 页数 / 页型构成 | 25 页：cover 1 / section 6 / toc 1 / content 16 / thanks 1（与参考一致） |
| **文本覆盖** | **100%**（25/25 页；每页的标题 / kicker / lead / 卡片 / 表格 / note / 目录条全部出现） |
| **平均差异像素**（亮度差 ≥ 40） | **2.6%**（最好 1.1% 目录页，最差 4.0% 表格+note 页） |
| 平均亮度差 | 4.6 / 255 |
| 元素规模 | 324 个元素（text 208 / shape 112 / table 4） |
| 用到的 schema 能力 | `styles` 18 个命名类、`theme.vars` 28 个变量、`theme.light.vars`、`action=goto`、`focusGroup`、`type/name`、`chrome`、`transition`、`autoplay` |

逐页明细见 `bench/reports/report-pages.md`，并排对照图在 `bench/build/pages/pNN-side.png`（上=参考，下=我们）。

残余差异来源（都不是语义差异）：
- 参考是**流式排版**（`grid` + `clamp()` 字号），我们是 **1280×720 绝对坐标** —— 卡片高度/行距按估算折行，会有几像素偏差；
- 参考 `.bg` 是两层全屏径向光晕，我们用两个全画布 `radial-gradient` 形状近似；
- 参考 h1 是 `span` 上的 inline 渐变文字，我们整行宽度做渐变，起色略有不同。

## 3. 还原时补进 schema 的 4 个能力

| 缺什么 | 为什么 | 补了什么 |
| --- | --- | --- |
| 参考有 4 页是 `<table>` | 我们没有表格元素；用矩形+文字硬凑要 20+ 元素、还易错 | **`props.type = "table"`**（`header` / `rows` / `size` / `stripe`），渲染 `el-table > table > thead/tbody`，校验列数一致 |
| 参考有 28 个 CSS 变量（`--cyan/--violet/--card/--line/--glow-1/--shadow…`） | 只有 4 个主题色，其余只能塞进 `css` 黑盒，主题化就断了 | **`theme.vars`**（名字→值，输出 `:root{--x:…}`）+ **`theme.light.vars`**（明暗各一套） |
| `states` 要写 `color` / `transform` | 白名单里没有 `color`（遗漏），`transform` 被有意排除（几何归 frame）——但 hover 抬升/变色是常见写法 | 白名单补 `color`（79→80 项）；`states` 单独放开 `transform/translate/scale/rotate` |
| 内容页要「内容不足时垂直居中」 | 参考靠 `.slide > *:first-child{margin-top:auto}` 做安全居中 | 不需要新字段：生成器算高度后整体加位移（`bench/decks/build_reference_deck.py` 的 `build_content`） |

## 4. 组件 → schema 的映射表（还原配方）

| 参考里的东西 | 我们用什么表示 |
| --- | --- |
| `<section class="slide" data-type>` | `slide.type`（cover / section / toc / content / thanks） |
| `data-title` | `slide.name`（同时喂给目录抽屉） |
| `.kicker` | `text` + class `kicker`（letter-spacing / uppercase） |
| `h1` / `h2` | `text` + class `h1` + `h1-grad`（`background:linear-gradient…; background-clip:text; color:transparent`）/ `h2` |
| `.lead` | `text` + class `lead` |
| `.badge` / `.tags span` | `text` + class `badge` / `tag`（胶囊：`border` + `border-radius:999px`） |
| `.section-num` / `.section-title` | `text` + class（115.2px 数字 / 40px 标题，`opacity:.85`） |
| `.grid.g3 > .item(b + p)` | **3 个元素**：`shape`（class `card`，`action:focus` + `focusGroup`）+ `text`(class `card-t`) + `text`(class `card-b`) |
| `.table-wrap > table` | `props.type = "table"` + class `table`（圆角/描边走 `style`） |
| `section.note > p` | `text` + class `note`（`background:var(--hl-bg); border:1px solid var(--hl-line)`） |
| `.toc-list > button.toc-entry[data-goto]` | `shape`（class `toc-item`）+ 2 个 `text`（序号/标题），三者都挂 **`action: {type:"goto", slide:"sN"}`** |
| `.slide > *` 的 `max-width` + 安全居中 | 生成器：内容宽 1162、左右 59；内容不足一屏时整体下移居中 |
| `.bg` 两层径向光晕 | 每页两个全画布 `shape`，`fill` 用 `radial-gradient(...)`（`fill` 允许渐变） |
| `--cyan/--ink/--muted/--bg` | `theme.colors.{accent,fg,muted,bg}` |
| 其余 28 个 `--*` 变量 | `theme.vars`（明暗各一套） |
| `.slide.on` 过渡 `.34s` | `transition: {type:"slide-y", distance:14, duration:340}` |
| `__AUTOPLAY__` 配置 | `autoplay: {enabled, autoStart:false, autoStartDelay:0.8, defaultDuration:2.0, slideDelay:1.5}` |
| 进度条 / 圆点 / 计数 / 目录 / 提示 / 无 nav | `chrome: {progress, dots, counter, outline, hint} = true`，`nav` 按参考显示为 true |
| `.foldable` 类（9 页） | 参考里只打了 class、**没有 `.extra` 项也没有 `.fold-more` 按钮**（实测 DOM 里 0 个）→ 还原时按普通 5 卡片渲染；折叠能力我们在 `bench/build/s5.hppt.json` 单独验证 |

## 5. 还原出来的 deck 长什么样（节选）

```jsonc
{
  "theme": {
    "colors": { "bg": "#05080f", "fg": "#e6edf7", "accent": "#22d3ee", "muted": "#9aa8bd" },
    "vars": { "violet": "#a78bfa", "line": "rgba(148,163,184,.16)", "card": "rgba(15,25,48,.72)",
              "glow-1": "rgba(59,130,246,.18)", "shadow": "0 18px 50px rgba(0,0,0,.45)" },
    "light": { "bg": "#f5f8fd", "fg": "#0f172a", "accent": "#0e7490", "muted": "#526078",
               "vars": { "line": "rgba(15,23,42,.12)", "card": "rgba(255,255,255,.88)" } }
  },
  "styles": {
    "card": { "background": "var(--card)", "border": "1px solid var(--line)",
              "border-radius": "14px", "box-shadow": "var(--shadow)" },
    "kicker": { "letter-spacing": ".22em", "text-transform": "uppercase" },
    "h1-grad": { "background": "linear-gradient(120deg,var(--fg),var(--accent) 45%,var(--violet))",
                 "background-clip": "text", "color": "transparent" }
  },
  "slides": [
    { "id": "s4", "type": "content", "name": "什么是 Pi",
      "elements": [
        { "id": "s4-t1", "frame": { "x": 59, "y": 236, "w": 1162, "h": 16.8 },
          "props": { "type": "text", "text": "1.1", "size": 12, "weight": 800,
                     "color": "var(--accent)", "align": "left" }, "classes": ["kicker"] },
        { "id": "s4-s2", "frame": { "x": 59, "y": 400, "w": 378, "h": 91 },
          "props": { "type": "shape", "fill": "var(--card)", "radius": 14 },
          "classes": ["card"], "action": { "type": "focus" }, "focusGroup": "g3-0-0" }
      ] }
  ]
}
```

## 6. 这份样例同时充当「schema 用法大全」

| schema 字段 | 在哪页能看到 |
| --- | --- |
| `type` 五种页型 | s1 cover / s2 section / s3 toc / s4…s24 content / s25 thanks |
| `styles` 命名类 | 全部页面（18 个类） |
| `theme.vars` + `theme.light.vars` | 全部页面（`var(--line)`、`var(--card)`、`var(--glow-1)`） |
| `props.type = table` | s6 / s12 / s15 / s20 |
| `action = goto` | s3 目录页 6 条 |
| `action = focus` + `focusGroup` | 全部 56 张卡片 |
| `style`（元素级 CSS） | s20 的 note（`padding:16px 18px`） |
| `chrome` / `transition` / `autoplay` | deck 级，全篇生效 |

其它能力（步骤 `stepMode`、聚光灯、折叠 `foldable`、`states` 交互态、`action=toggle`）在
`bench/build/steps.hppt.json` 与 `bench/build/s5.hppt.json` 里演示，两份合计覆盖了 schema 的其余字段。

## 7. 复算与校验

```bash
# 只跑校验（不导出）
cd src && cargo run --bin hppt-export -- ../bench/build/reference.hppt.json /tmp/x.html
# 逐页对比（约 2 分钟，25 页 × 2 张截图）
python3 bench/checks/compare_pages.py
```
