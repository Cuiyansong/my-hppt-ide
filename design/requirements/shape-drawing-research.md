# 调研：图形绘制（形状 / 线条 / 图标）——CSS 还是 SVG？

- **类型**：技术调研（技术与方案选型），不是任务清单
- **状态**：📝 调研结论（待原型验证，见 §9）
- **范围**：`src/`（渲染 / 模型 / 校验 / 编辑器 webview）、`docs/deck-schema.md`、导出单文件 HTML
- **相关**：`design/requirements/ppt-editor-feature-research.md`（§2 已把「形状 8 种」列为 P0、「图标库」P1、「线条/连接线」P2）、`design/designs/design-schemes-plan.md`（主题变量 `--fg/--accent/--card/…`）
- **一句话结论**：**分两档走 —— 常用形状用 CSS（现有 `Props::Shape` 加 `preset`，零新渲染路径）；线条/箭头/图标/自由路径才上内联 `<svg>`（新增 `Props::Svg`，但要白名单净化）。`<canvas>` 明确不做。**

---

## 1. 现状（代码事实，先对齐起点）

| 事实 | 位置 | 对方案的意义 |
| --- | --- | --- |
| 元素只有 3 类：`Text` / `Shape { fill, radius }` / `Table` | `src/src/model.rs:911` | 形状目前**只有圆角矩形**，`fill` 支持纯色 / `var(--x)` / 三种渐变（`model.rs:2413 valid_fill`） |
| 元素 DOM 是绝对定位 div：`.el.e-s1-e2.c-h2`，几何写在 `.e-*` 的 `left/top/width/height` | `src/src/render.rs:252`（`props_decls`）、`:344 element_div` | 形状 = div 的 `background` + `border-radius`（`render.rs:268`） |
| `Element.style` 是 CSS 声明 map，白名单 79 项，**含** `clip-path` / `background-image` / `filter` / `box-shadow` / `mix-blend-mode`；**不含** `transform`（几何归 `frame`，旋转归 `frame.rot` → `render.rs:251`） | `model.rs:870 STYLE_WHITELIST`、`model.rs:893`、`model.rs:2391` | CSS 路线的能力上限**已经很高**：`clip-path: polygon()/circle()/ellipse()/inset()` 现在就能写进 `style` |
| 值校验禁 `; { } < > \`、换行、`url(` / `expression(` / `javascript:` / `@import`，长度 ≤200 | `model.rs:2395 valid_style_value` | 已经有 XSS 闸门，但它**不是给 SVG 用的**（SVG 需要标签级白名单） |
| 渲染一次产出：预览壳、编辑壳、导出件**共用** `slide_html()` | `render.rs:426` 起 | 新图形只要进 `slide_html`，预览 + 导出 + 编辑三处自动一致（这是本项目最大红利） |
| 缩放用 CSS 变量 `--k` + `transform: translate(..) scale(var(--k))` 作用在 `.stage` | `render.rs:1746`、`:1329` | **矢量缩放天然成立**（CSS 形状与 SVG 都是矢量）；位图会糊 |
| 主题是 `html[data-theme="<id>"]` 上的 CSS 变量（`--bg/--fg/--accent/--card/--line/--violet`…） | `themes.all.json`、`render.rs:34 theme_css` | **图形必须吃主题变量**（写死 hex 会破坏换主题）；内联 SVG 里 `fill="var(--accent)"` 可穿透 ✔，`background-image:url(data:...)` 里 ❌ |
| 导出是**单文件 HTML**，无外部资产、无 CDN | `render.rs:1838 export_document_with_scheme` | 禁止依赖外链图标字体；图标必须内联 |
| 交互能力（`action` / `hoverGroup` / `states` / `foldable` / `step`）都挂在元素 div 上 | `render.rs:344` 起、`docs/deck-schema.md` §2.11 | 新图形只要是 div（或 div 里包 svg），**交互 100% 复用**；`<canvas>` 会打断这一整条链 |
| 编辑器（② 工程）在 webview 里拖动/缩放/吸附，几何 IPC 回 Rust | `render.rs:823 IDE_JS`、`:1136 drag` | 「画图」手势可以完全在 `IDE_JS` 里做，不需要新框架 |
| `docs/deck.schema.json` 是 `include_str!` 进二进制的 schema（`main.rs:4837`） | — | 任何新字段都要同步 schema 文件 + `validate()` + 文档 |

## 2. 需求拆解（先把「图形」拆细，不然选型会打偏）

| # | 能力 | 例 | 难度 | 谁需要 |
| --- | --- | --- | --- | --- |
| C1 | **基本形状** | 矩形 / 圆角矩形 / 胶囊 / 圆 / 椭圆 / 菱形 / 三角 / 平行四边形 / 箭头块 / 十字 | 低 | P0（几乎每份 deck 都有） |
| C2 | **线条 / 分隔线** | 直线、虚线、粗细、两端圆头 | 低 | P0/P1 |
| C3 | **箭头 / 连接线** | 直线箭头、折线、曲线、带端点箭头 | 中 | P2 |
| C4 | **图标** | Lucide 风格单色线性图标（约 1500 个） | 中（体积/许可/内联） | P1 |
| C5 | **自由路径 / 布尔运算** | 手绘、合并形状 | 高 | P3（明确不做，等同自研 PPT 引擎） |
| C6 | **图片 / 位图** | PNG/JPG 插入（非矢量） | 中（导出内联 base64 体积） | 独立议题，本文不展开 |
| C7 | 形状之上的排版/交互 | 形状里放文字、hover 变色、点击聚焦、出现步骤 | — | 全都要（现有机制天然支持） |

**范围建议**：本次调研覆盖 C1–C4，C5 明确不做，C6 另开一篇。

## 3. 候选方案对比

### 方案 A：CSS 形状（`Props::Shape` + `preset`）

```jsonc
{ "props": { "type": "shape", "preset": "triangle", "fill": "var(--accent)", "radius": 0 } }
```
渲染仍是那个 div，只是多一条 `clip-path`：
```css
.e-s1-e7{background:var(--accent);border-radius:0;clip-path:polygon(50% 0,100% 100%,0 100%);}
```

| 优点 | 缺点 |
| --- | --- |
| **零新渲染路径**：预览/导出/编辑三处自动一致（都是 `slide_html`） | 形状能力受 CSS 限制：**描边只能"内外两色"**（`border` 会被 `clip-path` 裁掉！典型案例：三角形没有边线） |
| 主题变量 / 渐变 / 阴影 / `filter` 全部现成可用 | 箭头/折线/曲线做不了（`clip-path` 只能 polygon 直线段；曲线要 `path()` 支持度不足） |
| 交互（hover / focus / step / foldable / pointer-events）**直接复用** | 图标做不了（图标是路径数据，不是几何） |
| 校验最简单：只要 `preset` 在白名单里（枚举校验），零注入面 | 圆角三角形等「圆角 + 裁剪」组合需要 `clip-path:path()`/SVG，退化 |
| 体积最小（几十字节） | |
| 拖拽/缩放/旋转（`frame.rot`）无需改动 | |

**结论**：**C1 + C2 的 90% 用 A 就够了**（矩形/圆角/胶囊/圆/椭圆/菱形/三角/平行四边形/箭头块/十字），并且是**唯一不需要动 schema 渲染路径**的方案。

> 关键坑（必须写进实现）：`clip-path` 会裁掉 `border` 与 `box-shadow`。
> 想要"带描边的三角"要么用 `filter: drop-shadow()` 凑（丑），要么走方案 B。
> 若描边是硬需求（PPT 里很常见），**C1 也要用 B 的 svg 实现**。这是本次调研最需要拍板的一点（见 §9 假设 A1）。

### 方案 B：内联 `<svg>` 元素（`Props::Svg`）

```jsonc
{ "props": { "type": "svg", "viewBox": "0 0 24 24",
             "body": "<path d=\"M12 2 2 22h20z\"/>" } }
```
渲染：div 里放 `<svg viewBox="…" preserveAspectRatio="none"><…body…></svg>`，颜色用 `fill="var(--accent)"` / `currentColor`。

| 优点 | 缺点 |
| --- | --- |
| **任意形状**：多段路径、曲线、箭头端点、虚线描边、圆角连接（`stroke-linejoin:round`）全都行 | 要新增 **标签级白名单净化器**（见 §4 安全）：`<script>` / `onload=` / `<foreignObject>` / `<use href="http…">` 必须剔掉 |
| **一套实现同时解决 C1–C4**：形状 = 一段 path，图标 = Lucide 的 path，箭头 = line + marker | 图标库体积：内联后每个 icon ≈ 0.6–1.5 KB；放 10 个 = 10 KB（可接受，但要有上限/去重） |
| 描边/填充/虚线/圆头都对；`vector-effect="non-scaling-stroke"` 可保持线宽 | `preserveAspectRatio` 语义要定：拉伸（`none`）还是等比居中（`xMidYMid meet`，会留白） |
| 主题变量可穿透（`fill="var(--accent)"`），换主题自动变色 | 编辑器里命中/拖拽命中 svg 根元素（`pointer-events` 需按形状而不是包围盒，见 §5） |
| 矢量缩放（`--k`）无损 | `body` 是字符串 → 版本管理要加 `svg` 白名单净化；diff 可读性一般 |
| 导出仍是单文件（内联），无外链 | schema 要新增 variant（`docs/deck.schema.json` + `Props` 反序列化 + `validate()` + 编辑器属性面板） |

**结论**：**C3（线条/箭头）+ C4（图标）必须走 B**；**C1 若要描边也走 B**。

### 方案 C：`background-image: url("data:image/svg+xml,…")`

| 优点 | 缺点 |
| --- | --- |
| 元素模型完全不变（还是 div + `style.background-image`），**不用动 schema/校验/渲染** | **主题变量穿不透**（data URI 里 `var(--x)` 不解析）→ 换主题不变色 ❌ 与主题体系冲突 |
| 现有白名单允许 `background-image`（但 `valid_style_value` 禁 `url(`） | 需要放宽 `url(` 校验（又引入注入风险） |
| 图标/装饰一次性用 | 命中、hover 只能作用整体；文件可读性差（base64/百分号编码） |

**结论**：**不推荐**（仅在"绝对不动 schema 的临时 hack"时考虑）。

### 方案 D：`<canvas>`

| 结论 | 理由 |
| --- | --- |
| ❌ 不做 | 位图（`--k` 放大必糊）；不能吃 CSS 变量（要 JS 取色重绘，换主题要全量重算）；无 DOM 命中（拖拽、`action`/`hoverGroup`/`foldable`/`step` 全部要重写）；导出要 base64 进 HTML；打印/无障碍差；对"形状/线条/图标"这类矢量需求**纯负收益** |

### 方案 E：内嵌位图（PNG base64）

- 只用于 C6（真实图片/照片）：`<img src="data:image/png;base64,…">` 或 `background-image:url(data:…)`，导出单文件仍成立，但体积 +33%。
- 不适合形状/图标（糊、不可换色）。**本文不展开**，单独调研（含压缩、裁切、`object-fit`、`alt`、体积上限）。

### 对比总表

| 维度 | A · CSS 形状 | B · 内联 SVG | C · SVG data-URI | D · canvas | E · 位图 |
| --- | --- | --- | --- | --- | --- |
| 任意形状/曲线 | ✗（直线多边形） | ✔ | ✔ | ✔ | ✗ |
| 描边/虚线/线帽 | ✗（被裁剪） | ✔ | ✔ | ✔ | ✗ |
| 图标 | ✗ | ✔ | ✔ | ✗ | ✔（但糊） |
| 跟主题变量 | ✔ | ✔ | ✗ | ✗ | ✗ |
| 现有交互/步骤/hover 复用 | ✔ | ✔ | ✔(整体) | ✗ | ✔ |
| 复用 `slide_html`（预览=导出=编辑） | ✔ | ✔ | ✔ | ✗ | ✔ |
| 矢量缩放（`--k`） | ✔ | ✔ | ✔ | ✗ | ✗ |
| 导出单文件 | ✔ | ✔ | ✔ | ✔ | ✔（体积 ×1.33） |
| 新增注入面 | 无 | **有（要净化）** | 有 | 无 | 有（data URI） |
| 体积 | ~几十 B | 形状 ~200B / 图标 0.6–1.5KB | 相似 | ~几 KB | 大 |
| 实现成本（估算） | **低**（1–2 天） | 中（4–6 天：净化器 + variant + 面板 + 图标库） | 低（但主题破功） | 高 | 中 |

## 4. 安全：只有方案 B 需要新的闸门

现有闸门（`valid_style_value`）是**字符串关键字**级的，对 SVG 标签无能为力。内联 `<svg>` 必须做**标签/属性白名单**：

| 允许的标签 | `svg g path rect circle ellipse line polyline polygon text(可选) defs linearGradient radialGradient stop marker clipPath symbol` |
| --- | --- |
| 允许的属性 | `d cx cy r rx ry x y x1 y1 x2 y2 points width height viewBox preserveAspectRatio fill stroke stroke-width stroke-linecap stroke-linejoin stroke-dasharray stroke-dashoffset opacity fill-opacity stroke-opacity transform(仅 svg 内部) marker-start marker-end orient refX refY offset stop-color stop-opacity` |
| **一律拒绝** | `<script>` `<foreignObject>` `<use href>` `<image>` `<iframe`、任何 `on*=` 事件属性、任何 `href`/`xlink:href`、任何 `style=` 里带 `url(`/`expression(`、`javascript:` |
| 数值约束 | `viewBox` 必须 `4 个数` 且范围合理；路径 `d` 只允许 `M L H V C S Q T A Z` 与数字/空格/逗号/`-`/`.`（**不允许多余字母**）；总长度 ≤ 8 KB |
| 实现 | 「解析出标签+属性名 → 比对白名单 → 重新序列化」的**重建式**净化（不是正则删除；删不干净等于没做）。单测用恶意样例集（`<svg><script>`、`<svg onload>`、`<use href=http://…>`、`<foreignObject><body onload>`、`d="M0 0 L1 1" x="…"` 注入等） |

> 净化后的 `body` 与 `viewBox` 才允许进入 deck；编辑器侧「导入 SVG 文件」也走同一个净化器。

## 5. 交互：怎么"画"出来

编辑器里已有拖拽/缩放/吸附（`IDE_JS`，`render.rs:823` / `:1136 drag`）。图形的新交互可以完全复用这套：

| 手势 | 实现要点 |
| --- | --- |
| 工具栏「+ 元素 ▾」列出形状/线条/图标 | 选中后**在画布上拖一个矩形** → 换算成 `frame` + `preset`/`svg`，与现有 `add_element` 走同一条 IPC |
| 快速画形状 | 空画布上按住鼠标 + 拖 → 新建形状（`drag.mode = 'create'`，复用现有 `dx/dy` 换算与吸附 `bestSnap`） |
| 改形状种类 | 属性面板里换 `preset`（同 frame、同 fill） |
| 调整手柄 | 方案 A：只有 8 个缩放手柄（现有）。方案 B 的图标/线条：可加 `adjust` 端点手柄（P2，跟连接线一起） |
| 命中 | 形状 div 整块命中（含透明区域）→ 需要 `clip-path` 命中还是包围盒命中？建议**包围盒命中**（与 PPT 一致，好拖） |
| 交互属性 | `action` / `hoverGroup` / `states` / `foldable` / `step` 全在元素 div 上，形状/图标自动获得 |
| 图标目录 | 侧栏弹「图标选择器」（搜索 Lucide 名称），选中即内联净化后的 path；**不引外部字体/网络**（gpui-kit 已内置 Lucide 资产可借思路，但导出的 HTML 必须内联，不能引用） |

## 6. 数据模型提案（最小改动）

```jsonc
// 方案 A：现有 Shape 加一个可选 preset（缺省 "rect" → 兼容所有老 deck）
"props": { "type": "shape", "preset": "triangle", "fill": "var(--accent)", "radius": 0 }

// 方案 B：新增 svg 元素
"props": { "type": "svg", "viewBox": "0 0 24 24", "body": "<path d=\"…\"/>",
           "fill": "var(--accent)", "stroke": "none", "strokeWidth": 1.5 }
```

- `preset` 枚举：`rect rounded pill circle ellipse diamond triangle triangle-down parallelogram arrow-block cross star line divider dot`（先给 8–12 种，够用）。
- `Props::Svg` 里 `fill/stroke` 走 `valid_color`（含 `var(--x)` / `currentColor` / `none`），与现有 `Props::Shape.fill` 同源；`body` 走 §4 的净化器。
- 版本：`DECK_VERSION` 保持 `0.1.0`（**字段可选、向后兼容**：老文件没有 `preset` → rect；没有 `svg` 类型自然不出现）；`docs/deck.schema.json` 加 `$defs` 里的 `preset` 枚举与 `SvgProps`。
- 校验新增：`preset` 在枚举内；`svg.body` 通过净化且 ≤8 KB；`viewBox` 4 数；`svg` 元素不允许 `classes` 里的文字类（`h1`–`h5`）之类的组合（或允许但无效果，明确写进文档）。

## 7. 落点清单（要改哪些文件/函数）

| 位置 | 改动 |
| --- | --- |
| `src/src/model.rs`：`Props`（`:911`）、`validate()`、`STYLE_WHITELIST`（无需新增 SVG 用属性）、新增 `svg_sanitize()`、`SHAPE_PRESETS` 常量 | 新 variant + 净化 + 枚举校验 |
| `src/src/render.rs`：`props_decls()`（`:265` 附近 Shape 分支）、`element_div()`（`:344`）、`ESC` 工具 | preset → `clip-path`/`border-radius` 表；`Props::Svg` → 内联 `<svg>`；保证 `esc()` 不被绕过 |
| `src/src/render.rs`：`IDE_JS`（`:823`） | 拖拽创建形状（`create` 模式）、图标/形状选择器回调 |
| `src/src/main.rs` | 工具栏 `+ 元素 ▾` 加「形状 / 线条 / 图标」入口；属性面板加 `preset` 选择；`add_element` op 支持 `preset` / `svg` |
| `docs/deck.schema.json` + `docs/deck-schema.md` | `props.preset` 枚举、`Props::Svg`、安全白名单、示例 |
| `bench/checks/` | 新检查 `check_shape.py`：导出件里每种 preset 的 `clip-path` 正确、主题切换后颜色跟随、`svg` 元素被净化、图标在导出件里是内联（无外链） |

## 8. 分阶段建议（估算，基于上面成本）

| 阶段 | 内容 | 估算 | 验收 |
| --- | --- | --- | --- |
| **S1 · CSS 形状** | `Props::Shape.preset`（8–12 种）+ 工具栏入口 + 属性面板换种类 + `validate` 枚举 + 文档/schema + `check_shape.py` | 1–2 天 | 导出件里 12 种形状都能画、换主题自动变色、`cargo test` + bench 全绿 |
| **S2 · 内联 SVG 元素** | `Props::Svg` + **净化器（含恶意样例单测）** + `viewBox/preserveAspectRatio` 规则 + 引入 Lucide 图标子集（内联、带体积上限） | 3–4 天 | 恶意 SVG 样例全部被拒；图标/形状换主题变色；导出件无外链；图标 ≥20 个可选 |
| **S3 · 线条/箭头/连接线** | 线的 `preset`（A）或 `svg`（B）；箭头 `marker`；端点 `adjust` 手柄；吸附到元素（连接线粘住方块） | 3–5 天 | 画一条带箭头的线、拖端点跟随吸附、导出与预览一致 |
| **S4（不做）** | 自由路径 / 布尔运算 / canvas 涂鸦 | — | — |

**推荐拍板**：S1 先做 A（快、零风险、覆盖 P0 的 90%）；S2 立刻补 B（把 `Props::Svg` 这块地基先立起来），之后描边需求回填到 B，A 只当"轻量矩形系"。
**A1 已实测**（`clip-path` 确实裁掉 `border`：三角形只剩底边有线），所以「带描边的形状」从第一天就归 B，别指望 A。**避免"两条路都能画三角形"的双真相**：文档写清「`rect/rounded/pill` 用 A；描边、曲线、箭头、图标一律用 B」。

## 9. 待验证假设（原型清单，排期前先做）

| # | 假设 | 怎么验（1 天内可做） | 实测（2026-12-30，Chrome headless） |
| --- | --- | --- | --- |
| **A1** | `clip-path` 裁掉 `border` → 方案 A 做不出描边三角 | 写一个最小 HTML：`clip-path:polygon()` + `border:2px solid`，截图确认（预期边线被裁） | ✅ **已确认**：`clip-path:polygon(50% 0,100% 100%,0 100%)` + `border:6px solid` 的三角，只剩**底边**那条粉线可见（两条斜边被裁掉）；同款不带 clip-path 的方块四边完整 → **方案 A 无法做描边三角**，描边形状必须走 B |
| A2 | 内联 SVG 里 `fill="var(--accent)"` 能跟随 `html[data-theme]` 换主题 | 最小 HTML：两个 theme 切换，读 computed `fill` | ✅ **已确认**：`<svg class="s1"><path d="…"/></svg>` + `.s1{fill:var(--accent)}` → computed `fill = rgb(56, 189, 248)`（= `--accent #38bdf8`）；path 的 inline `style="fill:var(--fg)"` 同样解析成 `--fg` → 主题变量可穿透内联 SVG |
| A3 | `--k` 缩放（`.stage` transform scale）下 SVG 与 `clip-path` 都清晰无锯齿 | 1280×720 → 缩到 50%/150% 截图 |
| A4 | 内联 SVG 能被 `hoverGroup` / `states.hover` 改色（`fill` 变化走 CSS 选择器 `.el:hover svg path{fill:…}`） | 最小 HTML：hover 前后读 computed `fill` |
| A5 | `preserveAspectRatio="none"` + 非等比 frame 拉伸图标是否可接受（变形） | 建议图标走 `xMidYMid meet`（等比居中留白），箭头走 `none`；做两个样例看观感 |
| A6 | 内联 20 个 Lucide 图标的导出体积增量（预期 < 25 KB） | 生成样例算字节数 |
| A7 | `clip-path` 在 `backdrop-filter` / `box-shadow` 共存时的退化（卡片裁形是否掉阴影） | 最小 HTML 截图 |

## 10. 风险

| 风险 | 对策 |
| --- | --- |
| SVG 净化器漏网 → 导出件 XSS（导出件会被别人打开） | 重建式白名单 + 恶意样例单测进 CI（`bench/checks`） + 单测断言 `<script>`/`on*`/`href` 一律不进 deck |
| 两条绘制路线（A/B）语义重复 → 数据双真相 | 文档写死分工：A 只做矩形系（无描边）；B 做描边/曲线/箭头/图标；属性面板的 `preset` 不提供"带描边"选项 |
| `clip-path` 与 `border-radius`/`box-shadow` 叠加踩坑 | 先做假设 A1/A7 的原型截图 |
| 图标库体积失控 | 只内置常用子集（≥20 个）+ 内联前按需选；单图标上限 2 KB；同一 icon 在同 deck 复用（可后续做 symbol 去重） |
| 编辑器拖拽创建与现有 `add_element` 的 frame 吸附不一致 | 走同一个 `bestSnap` 与 `add_element` op 路径，不新写一套 |
| 主题化被绕过（写死 hex） | `check_shape.py` 加一条：形状/图标的 fill/stroke 必须是 `var(--*)` 或 `currentColor`（枚举断言） |

---

## 11. 追问：**只用 SVG**（单轨）行不行？

> 结论：**行，而且更干净** —— 一套元素模型、一套安全闸门、所有形状天生带描边；
> 代价是每个形状多 ~150–300 B、所有形状都要过净化器、并且 `Props::Shape`（老 deck）要保留只读兼容。
> 工期与双轨**几乎一样**（省掉 CSS 那条分支，但净化器 + 预设生成器早晚都要写）。

### 11.1 实测（2026-12-30，Chrome headless，`/tmp/svgonly_probe.html`）

| 要验的事 | 结果 |
| --- | --- |
| `fill` / `stroke` 写在**元素 div** 上，能不能继承进 svg 的 path | ✅ `inherit_fill = rgb(56,189,248)`（`--accent`）、`inherit_stroke = rgb(244,114,182)` → **CSS 继承成立** |
| 加一个类（模拟 `hoverGroup` / `states.hover`）后 path 颜色跟不跟 | ✅ 加 `.hot` 后 `fill` 变成 `rgb(244,114,182)` → **现有 `states` / `hover` / `transition` 机制原样复用**（只要改的是 `fill` / `stroke` / `opacity` 这类可继承属性） |
| 圆角矩形 + 虚线描边 | ✅ `<rect rx="18" stroke-dasharray="12 8"/>` 正常（截图中间的虚线圆角框） |
| **形状投影**用什么 | `filter: drop-shadow()` → 沿**形状轮廓**投影（截图右上三角）；`box-shadow` → 沿**矩形框**投影（截图右下三角后面那个方块影）→ **形状投影一律用 `drop-shadow`**（双轨的 CSS 路线同样有这个问题，因为 `clip-path` 也裁掉 `box-shadow`） |
| 描边三角（双轨做不出的） | ✅ 粉填充 + 白描边完整（截图左上） |

### 11.2 单轨 vs 双轨

| 维度 | 双轨（A 现状 CSS + B SVG） | **单轨（只用 SVG）** |
| --- | --- | --- |
| 元素模型 | 两套：`Shape.preset` + `Props::Svg` | **一套**：只有 `Props::Svg`（`Shape` 退化成"矩形预设"的历史遗留） |
| 形状能力 | CSS 那半没有描边（A1 已实测） | **所有形状都有描边/虚线/圆角连接**，一致 |
| 交互/步骤/hover | 都行 | 都行（实测 `fill` 可继承 → 现有 `states` 写法不用改） |
| 主题化 | 都行 | 都行（实测 `var(--x)` 穿透） |
| 安全闸门 | 只需要 B 的净化器 | 只需要 B 的净化器，**但所有图形都过它**（单点，必须配恶意样例 CI） |
| 体积 | 矩形系 ~40 B | 每个形状 ~150–300 B（一页 20 个形状 ≈ +4 KB，可接受） |
| 投影/毛玻璃 | `drop-shadow` / 加在 div 上 | 同 |
| 属性面板 | 要分「预设形状 / SVG」两类 | 只有一个「形状」概念 + 种类下拉 |
| 实现工期 | S1 1–2 天 + S2 3–4 天 ≈ 5–6 天 | **S1′ 3–4 天**（净化器 + 12 种预设生成器 + 面板 + 测试），后面图标/线条直接复用 → 总工期持平或略短 |
| 迁移 | 无 | 老 `Props::Shape{fill,radius}` **保留只读渲染**（bench 基线不变），新建形状一律生成 svg |

### 11.3 单轨的实现要点（关键决策）

1. **存什么**：`Props::Svg { preset: Option<String>, viewBox, body, fill, stroke, strokeWidth }`
   —— `body` 是**展开后的路径**（真源，导出稳定、可读）；`preset` 只是**回显用的标签**（「三角」），改种类 = 用生成器重新展开。
   （反过来"只存 preset、渲染时展开"会让渲染依赖代码版本，换版本形状会变，不建议。）
2. **viewBox 用 frame 像素坐标**（`viewBox="0 0 w h"`，`preserveAspectRatio="none"`）：
   描边宽度单位 = 设计 px，跟幻灯片一起被 `--k` 缩放，不会出现"缩放后线变粗/变细"。
   **不要**用 `vector-effect="non-scaling-stroke"`：它把线宽钉在设备像素，`--k` 缩放后线与文字比例会崩。
3. **形状用 `preserveAspectRatio="none"`**（frame 拉伸时形状跟着拉伸，圆→椭圆，符合 PPT 语义）；**图标用 `xMidYMid meet`**（等比居中，不变形）。
4. **颜色一律走可继承属性**（`fill` / `stroke` 写在元素 div 的 CSS 上，或写 `var(--x)` / `currentColor`）→ 主题切换、`states.hover`、`transition` 全部现成。
5. **12 个预设由代码生成**（`SHAPE_PRESETS`）：`rect rounded pill circle ellipse diamond triangle triangle-down parallelogram arrow-block cross / line divider dot`；
   生成器是纯函数（输入 `w/h/strokeWidth` → 输出 `viewBox/body`），单测比对快照。
6. **老 `Props::Shape` 只读兼容**：渲染照旧（`background`+`border-radius`）；不自动改写 deck（避免动到 `bench/` 基线）；
   提供显式迁移（`{"op":"set_element","id":"…","toSvg":true}` 或编辑器里「转为 SVG 形状」按钮）。
7. **净化器变成唯一出入口**：预设生成的 body 也过一遍（防止生成器 bug 带出脏字符），另加"导入 SVG 文件/图标"走同一个入口。

### 11.4 单轨的风险

| 风险 | 对策 |
| --- | --- |
| 净化器单点失效 → 导出件 XSS | 重建式白名单 + 恶意样例集（`<script>` / `on*` / `href` / `<foreignObject>` / `<use>` / `url(`）+ CI 检查；生成器产出的 body 也过闸门 |
| 忘记用 `drop-shadow` 而用 `box-shadow` → 阴影是矩形框 | 文档 + `check_shape.py` 断言：形状元素的投影写法必须是 `filter: drop-shadow(...)` |
| `preserveAspectRatio` 用错 → 图标变形 / 形状留白 | 形状 `none`、图标 `meet` 写进 schema 注释与面板提示 |
| 一次改两种形状语义（`Shape` 与 `Svg` 并存） | 面板与 op 里新建只出 `Svg`；`Shape` 只在打开老 deck 时出现（只读），并给"转为 SVG 形状"入口 |
| 体积膨胀（一页很多形状） | 预设生成器输出尽量短（`<path d="M0 0H…">` 用相对指令）、单元素 body ≤ 2 KB |

### 11.5 单轨排期（替代 §8 的 S1/S2）

| 阶段 | 内容 | 估算 | 验收 |
| --- | --- | --- | --- |
| **S1′ · SVG 形状地基** | `Props::Svg`（含 `preset` 回显）+ 净化器（含恶意样例单测）+ 12 个预设生成器 + `viewBox=frame` 规则 + 工具栏/属性面板 + 老 `Shape` 只读兼容 + `check_shape.py` | 3–4 天 | 12 种形状能画能改、有描边、换主题变色、`drop-shadow` 生效、恶意 SVG 全被拒、`cargo test` + bench 全绿 |
| **S2′ · 图标** | Lucide 子集内联（≥20 个）+ 图标选择器 + `xMidYMid meet` + 体积上限 | 2–3 天 | 图标可选、不变形、换主题变色、导出无外链 |
| **S3′ · 线条/箭头/连接线** | `<line>/<polyline>` 预设 + `marker` 箭头 + 端点 `adjust` 手柄 + 吸附到元素 | 3–5 天 | 画带箭头线、拖端点吸附、预览=导出 |
| **S4′（不做）** | 自由路径 / 布尔运算 / canvas | — | — |

**若采纳单轨**：把 §8 的 S1/S2 替换成 S1′/S2′/S3′（§3 的方案 A 从"要实现的方案"降级为"历史兼容路径"），
`Props::Shape.preset` 这条不再实现（省掉一份 `clip-path` 表与"哪条路线能描边"的口径分歧）。

## 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-30 | 新建调研：现状梳理 + 5 方案对比 + 安全白名单 + 交互/数据模型/落点/分阶段 + 7 条待验假设。结论：C1/C2 用 CSS（`Props::Shape.preset`），C3/C4 用内联 SVG（`Props::Svg` + 净化器），canvas 不做；A1（`clip-path` 裁掉 border）是唯一需要先拍板的点。 |
| 2026-12-30 | 补 **§11 单轨（只用 SVG）**：4 条实测（`fill`/`stroke` 可从元素 div 继承 → 现有 `states`/`hover` 复用；`rect rx`+虚线描边正常；形状投影必须 `drop-shadow`，`box-shadow` 会按矩形框投；描边三角成立）+ 单轨 vs 双轨对比 + 实现要点（存展开后的 body、`viewBox=frame`、形状 `none`/图标 `meet`、不用 `non-scaling-stroke`、老 `Shape` 只读兼容）+ 排期 S1′–S3′。**待拍板：是否改单轨。** |
