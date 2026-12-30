# 调研：动态背景与流动光效（光源横扫 / 背景持续渐变 / 文字渐变流动）

- **类型**：技术调研（方案选型 + 可行性验证），不是任务清单
- **状态**：✅ **T1 已实现**（`theme.motion` 进 schema + 默认开 + `m-shimmer`/`m-breathe` + 四条闸门 + dark 文字光带从左往右）；`m-glow` 元素级光晕留到 T2
- **范围**：`src/src/render.rs`（导出壳 / `webkit_prefix_css` / 内置样式）、`themes.all.json`（主题变量）、`docs/deck-schema.md`
- **相关**：`design/requirements/shape-drawing-research.md`（§11 内联 SVG）、`design/designs/design-schemes-plan.md`（主题变量体系）
- **一句话结论**：**先用 CSS-only 做完（`@keyframes` + 伪元素 + `transform`/`opacity`/`filter`），把「动效」做成主题的一档（`design.motion` → `--m-*` 变量 + 3 个内置类），JS 只留给"鼠标跟光"这类交互特效；关键不是能不能做，而是"关得掉、冻得住、不烧电"。**

---

## 1. 现状（代码事实）

| 事实 | 位置 | 意义 |
| --- | --- | --- |
| `deck.css` 是**自由 CSS**，只做 `</style` 转义 + `webkit_prefix_css` 前缀补全 | `render.rs:204 safe_css`、`:205`、`main.rs` 里 `deck.css` 原样进导出件 `#user-css` | **`@keyframes` / `animation` / `@property` 现在就能写**（不需要改代码就能做动效） |
| 前缀器会保留 `@media` / `@keyframes` / 自定义属性，只改最内层声明 | `render.rs` 单测 `keeps_custom_props_selectors_and_at_rules`（`:2017`） | 用户写的 `@keyframes` 不会被改写坏 |
| 用户 CSS 排在 `.e-*` / 类规则 / 方案覆盖**之后** | 导出件里 `#user-css` 在 slides 之后 | `.e-s1-e1{…}` 这种规则能压过元素自带声明（已实测，见形状调研 §11） |
| `Element.style` 白名单**没有** `animation` / `transition`（有 `filter`/`opacity`/`mix-blend-mode`/`clip-path`） | `model.rs:870 STYLE_WHITELIST` | 动效**不能**写在元素 `style` 里；要么写 `deck.css`，要么走内置类（`builtin_styles()`） |
| 已有一等公民 `Element.transition { properties, duration, easing }` + `Element.states { hover, active }`，配 `hoverGroup` | `model.rs`（`Transition`）、`docs/deck-schema.md` §2.11 | **hover / 点击**的过渡已经能做（一次性、由交互触发），不是"持续播放" |
| 主题是 `html[data-theme]` 上的 CSS 变量（`--fg/--accent/--violet/--glow-1/--glow-2/--card/--line`） | `themes.all.json`、`render.rs:34 theme_css` | 动效的**颜色端点必须用 var()**，否则换主题就"穿帮" |
| 渐变文字是现成的：`h1-grad`（`background:linear-gradient(...);background-clip:text;color:transparent`，绘制在 `.tx > span` 上） | `model.rs builtin_styles()`、`render.rs:288 起` | 「文字渐变流动」= 给它加一条 `background-position` 的 `@keyframes`，**零结构改动** |
| 幻灯片缩放走 `.stage` 上的 `transform: … scale(var(--k))` | `render.rs:1746` | 动效**不要**动 `.stage` 自身的 transform（会打架）；动效层用**伪元素 / 内部 div** 自己的 transform |
| 导出件、预览壳共用同一份壳（含 `.slide.on` 当前页类、`autoplay`） | `render.rs:1902 export_document_with_scheme`、`:1272 preview_shell_with_scheme` | 动效写一次，预览=导出；且**能用 `.slide.on` 做"只有当前页在动"** |
| `autoplay` 是 JS 计时器翻页（2s/页默认） | `render.rs` 壳 JS | 翻页不销毁 DOM → CSS 动画**不重置**、继续播（想要"每页从头"需另加方案，见 §6 Q3） |

## 2. 需求拆解

| # | 效果 | 说明 | 层 |
| --- | --- | --- | --- |
| R1 | **背景环境光漂移** | 整页背景色/光晕缓慢变化（冷暖呼吸） | CSS |
| R2 | **光源横扫** | 一个柔光斑从左到右缓慢扫过（可无限循环） | CSS |
| R3 | **文字渐变流动** | 标题的渐变颜色沿文字流动（`background-position` 位移） | CSS |
| R4 | **局部强调呼吸** | 某卡片/高亮块的底色/光晕轻微呼吸 | CSS |
| R5 | 鼠标跟随 / 视差 / 多光斑路径 | 需要指针坐标或时间曲线 | JS（可选，P2） |
| R6 | **约束** | 可总开关；`prefers-reduced-motion` 生效；**打印/PDF 静态**；非当前页不动；换主题颜色自动跟；不卡；可**冻结到确定帧**给 bench 截图 | 必须 |

## 3. 候选方案

### A · CSS-only（`@keyframes` + 伪元素）

- 实现手段：
  - **光斑**：元素 `::before` 放一个大 `radial-gradient(closest-side, var(--glow-1), transparent 70%)`，`filter: blur(28px)`，`animation` 只动 `transform: translateX()`（合成层，最省）。
  - **背景呼吸**：整页 `::after` 铺 `radial-gradient(...)`，动 `filter: hue-rotate()/opacity`，或两层交叉 `opacity`。
  - **文字流动**：`background-size: 260% 100%` + `@keyframes` 动 `background-position`（作用面积只有文字，开销可接受）。
  - **渐变旋转**：`@property --ang{syntax:"<angle>"}` + `conic-gradient(from var(--ang), …)`（Safari 16.4+ / Chrome / FF 128+；老浏览器用 `@supports` 回退成静态）。
- 优点：零 JS、零新依赖、导出体积 ≈ 几百字节；**颜色全走主题变量**，换主题自动变；`slide.on` 就能做「只当前页在动」；不破坏 `--k` 缩放与几何模型。
- 缺点：不能读指针/时间曲线（只能用关键帧）；`@property` 有兼容底线；大面积 `background-position` 动画会掉帧（禁忌，见 §4）。

### B · CSS + 内联 SVG 滤镜

`feTurbulence` + `feDisplacementMap`（液体/噪点流动），或 SVG `<animate>` 动 `stop-color`。
- 优点：液体、噪点等"有机"效果 CSS 做不到。
- 缺点：在导出的单文件里要内联 SVG 定义（体积↑）；`<animate>`(SMIL) 已被现代浏览器"维护模式"对待；GPU 开销大（滤镜重算）；**性能不可控**。→ 只当"特定几页的装饰"，不做默认能力。

### C · JS（`requestAnimationFrame` / Web Animations API）

- 能做 R5（跟鼠标、缓动曲线、路径动画）。
- 代价：必须进 `deck.js` 或壳 JS；要处理暂停/恢复/销毁；**bench 截图不确定**（除非冻结）；用户"关动效"要有开关。
- 已有先例：`autoplay` 就是壳 JS 计时器（`apStart/apStop`），模式可复用。

### D · `<canvas>` / WebGL

- 与 `shape-drawing-research.md` §3 方案 D 同结论：**不做**（位图、抢 DOM、交互/命中全断、导出体积大）。

### E · 录屏视频 / GIF

- 体积大（一个 720p 5s 的 webm > 500KB、GIF 更大）、不可主题化、不可缩放、打印难看、不可暂停/循环控制。→ **不做**（除非要放"演示动画"这种内容，那是另一议题）。

### 对比

| 维度 | A · CSS-only | B · SVG 滤镜 | C · JS | D · canvas | E · 视频 |
| --- | --- | --- | --- | --- | --- |
| R1 环境光漂移 | ✔ | ✔ | ✔ | ✔ | ✔ |
| R2 光源横扫 | ✔（translate + blur） | ✔ | ✔ | ✔ | ✔ |
| R3 文字渐变流动 | ✔（background-position） | ~ | ✔ | ✗ | ✗ |
| R5 鼠标跟光 | ✗ | ~ | ✔ | ✔ | ✗ |
| 主题变量跟随 | ✔ | ✔ | ✔ | ✗（要 JS 重绘） | ✗ |
| 导出体积 | ~0.3 KB | 中（内联滤镜） | ~1–3 KB | 大 | 很大 |
| 性能（大面积） | ✔ 合成层 | ✗ 滤镜重算 | ✔ 可控 | ✔ | ✔ |
| 可冻结（bench 截图） | ✔（`getAnimations()` seek，已实测） | ✔ | 需自己实现 | ✗ | ✔ |
| `prefers-reduced-motion` | ✔（一条媒体查询） | ✔ | 要自己判断 | 要自己判断 | ✗ |
| 打印静态 | ✔（`@media print`） | ✔ | 要自己处理 | ✗ | ✗ |

**结论**：**R1–R4 用 A 就够了**；B 只作个别页面的装饰手段（P3）；C 只给 R5（P2，可选）；D/E 不做。

## 4. 落地配方（可直接抄，颜色全部用主题变量）

```css
/* 写进 deck.css 或（见 §6）由主题生成的 --m-* 变量驱动 */

/* ── R2 光源横扫：伪元素 + transform（只有合成，不掉帧） ── */
.e-s1::before{                     /* 或 .c-glow；给某一页/某个块加 */
  content:""; position:absolute; inset:0; overflow:hidden; pointer-events:none;
}
.e-s1::before{
  left:-30%; top:-40%; width:55%; height:180%;
  background: radial-gradient(closest-side, var(--glow-1), transparent 70%);
  filter: blur(28px);
  animation: mSweep var(--m-dur,7s) linear infinite;
}
@keyframes mSweep{ from{ transform: translateX(0) } to{ transform: translateX(280%) } }

/* ── R1 背景呼吸：整页 ::after 动 filter/opacity ── */
.stage::after{
  content:""; position:absolute; inset:0; pointer-events:none;
  background: radial-gradient(120% 80% at 20% 0, var(--glow-2), transparent 60%);
  animation: mDrift var(--m-dur-x,9s) ease-in-out infinite alternate;
}
@keyframes mDrift{ from{ filter:hue-rotate(0deg); opacity:.7 } to{ filter:hue-rotate(45deg); opacity:1 } }

/* ── R3 文字渐变流动：给已挂 h1-grad 的标题加（绘制在 .tx > span 上） ── */
.c-h1-grad{ background-size: 260% 100%; animation: mFlow 5s linear infinite; }
.c-h1-grad > .tx > span{ animation: inherit; }   /* 实际按现有渐变文字结构落点，见 §7 */
@keyframes mFlow{ from{ background-position:0% 50% } to{ background-position:200% 50% } }

/* ── R4 局部呼吸（卡片/highlight） ── */
.c-card{ animation: mBreathe 6s ease-in-out infinite alternate; }
@keyframes mBreathe{ from{ box-shadow:none } to{ box-shadow:0 0 0 1px var(--hl-line), 0 0 42px var(--hl-bg) } }

/* ── 渐变旋转（可选，@property，老浏览器自动退化成静态） ── */
@supports (background: conic-gradient(from var(--a), red, blue)) {
  @property --a{ syntax:"<angle>"; initial-value:0deg; inherits:false }
  .spin{ background: conic-gradient(from var(--a), var(--accent), var(--violet), var(--accent));
         animation: mSpin 6s linear infinite }
  @keyframes mSpin{ to{ --a:360deg } }
}
```

### 四条硬闸门（缺一个都会在真实使用里翻车）

```css
/* ① 尊重系统「减少动态效果」 */
@media (prefers-reduced-motion: reduce){ *{ animation:none !important; transition:none !important } }
/* ② 只有当前页在动（30 页 deck 不烧电、不卡） */
.slide:not(.on) *{ animation-play-state: paused !important }
/* ③ 打印 / 导 PDF 必须静态 */
@media print{ *{ animation:none !important; transition:none !important } }
/* ④ 编辑态（② 拖拽中）暂停：导出壳加 html.editing 类即可复用同一条 */
html.editing *{ animation-play-state: paused !important }
```
再补一条"总开关"：导出壳识别 `?noanim` / `prefers-reduced-motion` → 给 `<html>` 加 `no-anim` 类（同 ① 的规则），bench 截图与"我要静态版"都用它。

## 5. 实测（2026-12-30，Chrome headless）

| 要验的事 | 结果 |
| --- | --- |
| CSS `@keyframes` 在导出件里能跑（我们自己的 `#user-css` 通道） | ✅ 光斑 / 文字流动 / conic 三个动画同时跑（截图可见） |
| 大面积 `transform` + `filter: blur()` 的光斑 | ✅ 视觉正确（截图里底部左侧柔光） |
| **bench 截图可确定性冻结** | ✅ `document.getAnimations()[0]; a.pause(); a.currentTime = D*0.5` → computed `transform = matrix(1,0,0,1,300,0)`（正好 600px 的一半）；`playState = paused`。→ **bench 检查可用 pause+seek 冻到固定帧**（`check_motion.py` 的做法） |
| 只靠 `--virtual-time-budget` 截图能不能看出动画进度 | ⚠️ 不可靠（两次预算不同的截图可能完全相同）→ 必须用上面的 seek 冻结，**不要**靠"等一会儿再截" |
| `@property` 角度动画 | 结构可写（`conic-gradient(from var(--ang)…)`），现代 Chrome 已支持；老浏览器需 `@supports` 回退 |

## 6. 主题化与数据接口（建议）

### 6.1 T1 · 主题生成动效（推荐，零 schema 破坏）

`themes.all.json` 每套主题加 `design.motion`（与 `design.pages` 同构，纯数据、可被 AI 读）：

```jsonc
"motion": {
  "enabled": true,                  // 默认开：主题决定"这个主题该不该动"
  "glow":  { "dur": 7, "travel": 280, "blur": 28, "opacity": 0.9, "ease": "linear" },
  "ambient": { "dur": 9, "hue": 45, "opacity": [0.7, 1.0], "ease": "ease-in-out" },
  "textShimmer": { "dur": 5, "size": 260 },
  "reduceOn": ["prefers-reduced-motion", "print", "offSlide", "editing"]  // 四条闸门的声明
}
```
- 导出时（`render.rs`）生成：`:root{--m-dur:7s;--m-mul:…}` + 内置 `@keyframes mSweep/mDrift/mFlow/mBreathe`（**只在 `enabled=true` 且用户没关时输出**，否则一行都不发，保证静态版体积不变）。
- 内置类（`builtin_styles()`，和 `h1-grad` 一个套路）：`m-glow`（光斑层）、`m-shimmer`（文字流动）、`m-breathe`（块呼吸）→ AI 用现成 op 就能施加：`{"op":"set_element","id":"s1-e2","classes":["h1-grad","m-shimmer"]}`。
- 四条闸门（§4）由生成器统一输出，**不交给作者写**（写了会漏）。
- 关闭粒度（从粗到细）：`deck.css` 里 `html{--m-off}` / `deck.theme.motion=false`（新增可选字段）/ 单元素不挂类 / `?noanim`。

### 6.2 T2 · 每页/每元素
- **元素级**：挂/不挂内置类（0 结构改动，靠 `classes`）。
- **页级**：`slide.type` 里已有 `cover/section/toc/content/thanks` → 可以让「封面/章节页动、内容页不动」（在生成器里按 `data-type` 出规则，例如 `.slide[data-type="cover"] .c-m-glow{…}`）。
- 若需要显式开关，再加 `slide.motion: bool`（默认继承主题）。

### 6.3 T3 · JS（可选，P2）
- 壳 JS 加一个极小的"指针跟光"：`pointermove` → 更新 `--mx/--my`，CSS 用 `radial-gradient(at var(--mx) var(--my), …)`；**不新建 rAF 循环**（事件驱动，天然省电），且 `reduce`/`no-anim` 时不绑定。
- 多光斑路径/缓动曲线交给 `deck.js`（用户自己的 JS 已经支持）。

## 7. 落点清单

| 位置 | 改动 |
| --- | --- |
| `themes.all.json` | 4 套主题各加 `design.motion`（enabled/glow/ambient/textShimmer） |
| `src/src/model.rs` | `DesignMotion` 结构（`DesignSpec` 里挂）；`builtin_styles()` 增加 `m-glow/m-shimmer/m-breathe`；`validate` 校验 motion 数值范围 |
| `src/src/render.rs` | `motion_css(deck)`（生成 `--m-*` + `@keyframes` + 四条闸门）；把 `m-*` 类接进 `slide_html` 的类规则（内置类同 `h1`–`h5`/`h1-grad`）；导出壳 JS 加 `noanim`/reduced-motion → `<html class="no-anim">`；`theme_chat_context` 里把 `design.motion` 打印给模型看 |
| `src/src/main.rs` | `theme_chat_context` 增加「动效」段（主题给了哪些 motion、允许哪些类）；OPS_GUIDE 补一句「动效只能用内置类 `m-glow/m-shimmer/m-breathe`，不要自己写 `@keyframes`」 |
| `docs/deck-schema.md` | 新增 §2.17 动效（内置类 + 四条闸门 + 关闭方式 + 性能禁忌） |
| `bench/checks/check_motion.py` | ① 冻结到 0.2/0.6 两帧 → 像素不同（**在动**）；② `noanim` → 两帧像素相同（**关得掉**）；③ `prefers-reduced-motion` 模拟 → 静态；④ 非当前页 `animation-play-state: paused`；⑤ 主题切换后光斑颜色跟随（computed color 变了）；⑥ 导出体积增量 < 2 KB |

## 8. 分阶段

| 阶段 | 内容 | 估算 | 验收 |
| --- | --- | --- | --- |
| **T1 · CSS 动效 + 主题档** | `design.motion` 四套数据 + `motion_css()` + 3 个内置类 + 四条闸门 + `theme_chat_context` 补段 | 2–3 天 | 封面上有光斑横扫、标题渐变流动；`?noanim` 静态；打印静态；非当前页 paused；`check_motion.py` 6 项全过 |
| **T2 · 细化粒度** | 按页型（cover/section）开关；`slide.motion` 可选字段；面板/菜单里"动效 开/关" | 1–2 天 | 关闭后导出体积/样式与现在一致（零残留） |
| **T3 · 指针跟光（JS）** | 壳 JS `pointermove → --mx/--my`；`reduce`/`noanim` 不绑定 | 1–2 天 | 移动鼠标光斑跟随；关掉动效后无监听（可用 DevTools 验） |
| **不做** | canvas / WebGL / 视频 / GIF | — | — |

## 9. 风险与禁忌

| 风险 | 对策 |
| --- | --- |
| 大面积 `background-position` / `box-shadow` 动画 → 每帧重绘，笔记本掉帧 | **只动** `transform` / `opacity` / `filter`；`background-position` 只允许在文字渐变（面积小）上用；`box-shadow` 呼吸改成 `opacity` 或 `filter` |
| 30 页全在动 → 烧电 | `.slide:not(.on) *{animation-play-state:paused}`（§4 闸门②） |
| 打印/PDF 把中间帧印出来 | `@media print{animation:none!important}`（闸门③） |
| 前庭功能障碍用户不适 | `prefers-reduced-motion`（闸门①）+ 每页 ≤1 个持续动效 + 周期 ≥4s + 不闪烁 |
| bench 截图不确定（假红/假绿） | 用 `pause()+currentTime` 冻结到固定帧（§5 已实测）；禁止靠 sleeping/`--virtual-time-budget` 赌 |
| 颜色写死 → 换主题穿帮 | 所有 keyframes 只引用 `var(--glow-1/--glow-2/--accent/--violet)`；`check_motion.py` 加"换主题后光斑颜色变了"这条 |
| `@property` 兼容（Safari < 16.4） | `@supports` 包住，退化静态；不把"必须动"的效果建立在它上面 |
| 动画与 `.stage` 的 `--k` 缩放/翻页过渡叠加异常 | 动效只作用在**伪元素/内部层**的 `transform`；禁止对 `.stage`/`.slide` 自身动 `transform` |

## 10. 待拍板的问题

- **Q1**：动效是**主题默认开启**（每套主题带一套动效，导出就有），还是**默认关闭、作者显式挂类**？（建议：主题给 `enabled`，`dark/jbf-dark` 开、`light/jbf-blue` 关——与四套主题"显示 vs 打印"的定位一致）
- **Q2**：`deck.theme.motion` 要不要做成 schema 字段（可选布尔）？还是只走 `deck.css`/`?noanim`？
- **Q3**：翻页时动效**继续播**（现状，CSS 不重置）还是**每页从头播**？（建议继续播，零成本；要"从头"就得在 `.slide.on` 上重触发 `animation-name`，有闪烁风险）
- **Q4**：`m-*` 内置类名字是否要和形状的 `m-`（motion）前缀统一约定？（`m-glow/m-shimmer/m-breathe` 已够，避免与 `m-` 其它含义冲突）

## 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-30 | 新建调研：现状（自由 `deck.css` + 前缀器保留 `@keyframes` + 白名单无 animation + 已有 `states/transition`）、需求 R1–R6、5 方案对比（结论 CSS-only）、可直接抄的配方 + 四条硬闸门、实测 4 条（含 `getAnimations()` 冻结可行 / 虚拟时间不可靠）、主题化数据接口 `design.motion` 与三个内置类、落点/分阶段/风险、4 个待拍板问题。 |

| 2026-12-30 | **T1 实现**（按拍板 Q1 默认开 / Q2 `theme.motion` 进 schema / Q3 翻页继续播 / Q4 统一 `m-` 前缀）：`themes.all.json` 四套 `design.spec.motion`；`motion_css()` 发 `.slide::before` 光源层（dark 左上→右下 16s）+ `@keyframes mGlowDiag/mTextFlow/mBreathe` + 四条闸门；内置类 `m-shimmer`/`m-breathe`（`m-glow` 元素级光晕待 T2）；`bench/checks/check_motion.py` 17 项 + 3 条单测。**过程中抓到一个真 bug：闸门用了 `.slide:not(.on)`，而当前页的类是 `.active` → 所有页都被暂停（截图因为 `pause()+seek` 才看起来在动）。** |

| 2026-12-30 | **改为「只影响文字颜色」**（用户不想背景出现光斑）：`design.spec.motion.glow.target` 新增（`text` 默认 / `background` 保留），`motion_css()` 按 target 分流；四套主题改 `text` → 生成 `.slide.active .el-text:not(.m-nosweep) > .tx > span` 的文字光带（`background-image: linear-gradient(100deg, currentColor …, var(--accent) …, currentColor)` + `background-clip:text` + 动 `background-position`，16s 左→右），**不再生成 `.slide::before`**；渲染时给「自带渐变」的文本元素挂 `m-nosweep`（`is_grad_text_el()`）避免盖掉 `h1-grad`。另修掉一个闸门 bug：`html.no-anim a, b` 只给第一条选择题加前缀 → b 变成**无条件** `animation:none!important`（文字光带因此完全不动），现已逐条加前缀并加断言。`check_motion.py` 重写为 25 项（含「背景 image none / 背景色未变 / ::before content none」）。 |

| 2026-12-30 | **光效收窄到「只给首页标题」**（四套主题一致）：选择器 `html[data-theme="<id>"] .slide.active[data-type="cover"] .c-h1…`；按主题封面标题样式分流——渐变主题（dark/jbf-dark）只给 `h1-grad` 加 `background-size:250%` 并动 `background-position`（**保留自己的渐变**，不重写 background-image），纯色主题（light/jbf-blue）盖 `currentColor+var(--accent)` 光带；去掉上一版的「整页文字 span 光带」与 `m-nosweep` 机制。`check_motion.py` → 28 项（新增「封面副标/标签、其它页 h2 的 animationName 都是 none」与「封面标题保留 120deg 渐变」）。 |

| 2026-12-30 | **渐变方向统一成「从左到右」**：文字光带 `linear-gradient(100deg, …)` → `90deg`（亮带边缘竖直、严格水平扫过）；内置 `h1-grad` 也从 `120deg` 改成 `90deg`（`model::builtin_styles()` 与标题样式预设 `set_title_style("grad")` 同改；deck 自己写的 `styles["h1-grad"]` 仍以 deck 为准 → 参考件那张 120deg 不受影响，`check_chrome` 照旧 19/19）。 |

| 2026-12-30 | **修方向（用户反馈"感觉是从右往左"）**：`background-position` 的百分比越大，背景图越靠左（偏移 = (1−图/容) × P），所以上一版 `-150% → 250%` 实际是**从右往左**——推导见 §4。改法：keyframes 递减 `95% → 5%`、`background-size` 300%（亮带整轮都在文字内扫，不是只在中间一小段可见），`mTextFlow`（`m-shimmer`）同步改成 `200% → 0%`。`check_motion.py` 改成按公式算「亮带中心 x = (1−size)·P + size/2」并要求两帧间 x 变大（且 P 递减）；像素级复核（把 `--m-glow-c1` 改成白色看 3 帧）：文字亮度重心 0.476 → 0.540 → 0.555，确认左→右。 |

| 2026-12-31 | **光带速度按容器宽度自适应**：`design.spec.motion.glow` 新增 `speed`（px/秒）；`render::cover_title_duration()` 在 `slide_html` 的 `.e-*` 规则里写入 `--m-glow-dur = 封面标题框宽 / speed`（clamp 5–40s）→ 越宽越慢、速度恒定（`glow.dur` 仅作兜底）。踩坑：第一版把这条 CSS 写到了 DOM 字符串里（`slide_html` 里 `out` 是 HTML、`rules` 才是 CSS），已挪到 rules 循环。`check_motion.py` → 29 项（时长按 `w/speed` 比对 + 「框宽砍到 1/3 → 时长也 1/3」）。 |

| 2026-12-31 | **首页 + 尾页都加光带，且往返**：选择器从 `[data-type="cover"]` 扩到 `[data-type="cover"]` 与 `[data-type="thanks"]`（`motion_css` 里对两种页各发一套；闸门 SELS 同步 7→11 条）；`animation` 加 `alternate` → 左→右（`95%→5%`）后自动反向（右→左），`--m-glow-dur` 仍是单程时长（宽度/速度自适应，尾页同样写）。`check_motion.py` → 36 项（+尾页两条 CSS 断言、`alternate` 断言、第一趟 P 递减/第二趟 P 递增的相位断言、`#末页` 打开时尾页标题确实在扫）。 |
