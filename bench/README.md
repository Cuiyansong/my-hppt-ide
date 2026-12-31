# 基准对比（参考样例 vs 我们的导出）

> **CI 入口**：`python3 bench/run_all.py` —— 重建全部基准 deck → 重新导出 → 跑 13 组检查 + Rust 单测 →
> 写 `bench/reports/report-summary.md`，任何一项失败即非 0 退出。GitHub Actions 见 `.github/workflows/ci.yml`。


用参考样例 `示例-交互式幻灯片.html`（25 页 / 6 种页型 / 完整 chrome）当基准：
从它抽出结构 → 生成我们的 deck → 导出 → 两边都用 Chrome 无头跑同一套探针，逐项比对放映行为。

## 目录结构

```
bench/
├── run_all.py            唯一入口（生成 → 构建 → 导出 → 检查 → 汇总）
├── common.py             目录约定 + Chrome/参考样例/导出二进制
├── fixtures/             输入：reference-slide.html（参考样例，唯一真源）
├── extract/              extract_reference.py：fixtures → build/reference.json
├── decks/                build_*.py：build/reference.json → build/*.hppt.json（5 个基准 deck）
├── checks/               check_*.py / compare*.py：build/*.export.html → reports/report-*.md
├── app/                  check_flow.py：GPUI 桌面三阶段流程回归（手动跑，不在 CI）
├── feature/              按 schema 功能归置的样例（**纳入 git**，见 feature/README.md）
│   └── interaction/      interact.hppt.json + interact.export.html + README.md（点击顺序 / hover）
├── reports/              检查报告（纳入 git，每次 run_all 重写）
├── docs/                 reference-schema.md（逐页还原的配方与 schema 增补）
└── build/                其余基准的中间产物（**忽略**，run_all 每次重建）：*.hppt.json / *.export.html
                          / harness-*.html / pages/*.png / chrome-*.png / reference.json
```

`feature/<name>/` 的产物**纳入 git**（跟 reports/ 一样），由 `run_all` 重写而不是忽略；
目前只有 `feature/interaction/`。目录约定与索引见 [`feature/README.md`](./feature/README.md)。

脚本里的路径一律从 `common.py` 取（`build()` / `report()` / `export_html()` / `deck()`），
不要在脚本里手写 `bench/` 相对路径。

## 一键回归（run_all）

```bash
python3 bench/run_all.py            # 全流程（约 1 分钟，逐页对比占大头）
python3 bench/run_all.py --list     # 只看步骤
HPPT_SKIP_BUILD=1 python3 bench/run_all.py   # 跳过 cargo build

# 可选环境变量：CHROME=<chrome 路径> · HPPT_REF_HTML=<参考 HTML>
```

它做的事（顺序有意义）：

1. **生成器**：`extract/extract_reference.py` → `decks/build_{bench,reference,steps,s5,interact}_deck.py`
2. **构建**：`cargo build --bin hppt-export`（无 GUI 的导出器）
3. **单测**：`cargo test --bin hppt-export`（8 个 model 测试，几秒）
4. **重新导出** 5 份基准 HTML —— **必须先导出再比对**：踩过「导出产物是旧的 → 对照结果假阳性」的坑
5. **13 组检查**：参考样例对照 / 步骤 / 自动播放 / 主题 / 交互 / 点击顺序+hover / 逐页还原 /
   编辑层 / 留边 / 目录滚动 / chrome / goto / 外观方案

| 步骤 | 当前 |
| --- | --- |
| 参考样例对照 `compare.py` | 26 / 26 |
| 步骤与过渡 `check_steps.py` | 30 / 30 |
| 自动播放 `check_autoplay.py` | 20 / 20 |
| 主题与防闪 `check_theme.py` | 17 / 17 |
| 交互 + 触摸 + 回退 `check_s5.py` | 31 / 31 |
| 点击顺序 + hover `check_interact.py` | 52 / 52 |
| 逐页还原 `compare_pages.py` | 文本覆盖 100%（25/25 页），平均差异 2.7% |
| Rust 单测 `cargo test` | 8 / 8 |

> 参考样例已放进 `bench/fixtures/reference-slide.html`（CI 里不依赖 `/tmp`）。
> 脚本通过 `bench/common.py` 找 Chrome（或 `CHROME` 环境变量）与参考样例（或 `HPPT_REF_HTML`）。

## 三步复现

```bash
# 0) 参考样例：把上传的示例文件放到 /tmp/ref-slide.html（或传参）
python3 bench/extract/extract_reference.py /tmp/ref-slide.html   # → bench/build/reference.json

# 1) 结构 → 我们的 deck（25 页，同页型/标题/文本/双主题色/chrome 开关）
python3 bench/decks/build_bench_deck.py                        # → bench/build/bench.hppt.json

# 2) 无界面导出（和 GUI 的「导出」按钮走同一个 render::export_document）
cd src && cargo run --bin hppt-export -- ../bench/build/bench.hppt.json ../bench/build/bench.export.html && cd ..

# 3) 对比（20 项检查）
python3 bench/checks/compare.py                                 # → bench/reports/report.md
```

## 对比怎么做

`compare.py` 生成一个「探针页」：把目标文件放进同源 `file://` iframe，在 iframe 里

1. **读静态结构**：`.slide` 数、`data-type` 序列、`.dots i` 数、`.counter` 文本、进度条宽度、
   nav 按钮数、目录条目数、主题按钮、hint、当前页
2. **派发真实事件**：`ArrowRight ×2`、`o`、`Escape`、`t`、`End`、`Home`、点第 7 个圆点、点目录第 5 条
3. 把观测写回探针页 → `--dump-dom` 抓出 → 与参考文件逐项对照

## 当前结果（S1）

**20 / 20 一致**（详见 `report.md`）：

| 项 | 参考 | 我们 |
| --- | --- | --- |
| 幻灯片数 / 页型构成 | 25 / cover,section×6,toc,content×16,thanks | 同 |
| 圆点数 / 目录条目 | 25 / 25 | 同 |
| 计数器 | `1 / 25` | 同 |
| 进度条宽度 | `4%` | 同 |
| nav 按钮 / 目录按钮 / 主题按钮 / hint | 2 / ✓ / ✓ / ✓ | 同 |
| `→ →` 翻页后 | 第 3 页，计数器 `3 / 25` | 同 |
| `O` 开目录 / `Esc` 关 | ✓ | 同 |
| `T` 切主题 | ✓（dark → light） | 同 |
| `End` / `Home` | 25 / 1 | 同 |
| 点圆点第 7 个 | 7 | 同 |
| 点目录第 5 条 | 5 | 同 |

## S2 专项检查（步骤 / 过渡）

`s2` 的行为参考文件里只由自动播放驱动（要等 S3 才能两边对照），所以 S2 用**自检**：

```bash
python3 bench/decks/build_steps_deck.py     # 3 页：reveal / focus+spotlight / 普通
cd src && cargo run --bin hppt-export -- ../bench/build/steps.hppt.json ../bench/build/steps.export.html && cd ..
python3 bench/checks/check_steps.py          # 30 项断言 → bench/reports/report-steps.md
```

覆盖：过渡参数落到 CSS（`--t-dist=14px`、`transition-duration=0.34s`、`opacity+transform`）、
reveal 起始全隐藏 / 每按一次多亮一组 / 走完才翻页、focus 进入即全部在场 / 第一次按只高亮一组且其余淡化到 .34、
`←` 先退步骤再退页、`←` 进入页带 `from-top`、`End`/普通页/末页边界。

> 探针里有一个 headless 陷阱：`--virtual-time-budget` 下 CSS 过渡不会推进，
> 所以先读过渡参数，再注入 `*{transition:none!important}` 只测最终态（脚本里已处理）。

当前 **30 / 30 通过**（`bench/reports/report-steps.md`）。

## S3 专项检查（自动播放）

```bash
python3 bench/checks/check_autoplay.py     # 20 项断言 → bench/reports/report-autoplay.md
```

覆盖：`P` 开始/暂停/恢复、按 P 立即亮第一组、每 0.6s 进一组、步骤走完 + `slideDelay` 才翻页、
focus 页进入即全部在场并轮流高亮、暂停 2s 完全不动、到末页自动停、键盘/圆点跳页打断播放。

## S4 专项检查（主题）

```bash
python3 bench/checks/check_theme.py        # 17 项断言 → bench/reports/report-theme.md
```

从 steps deck 派生两个变体（`mode=light`，`remember=true/false`）导出后各跑一遍：
载入即 light、`--bg` 与 chrome 变量跟随、按 `T` 切 dark、`remember=true` 写 localStorage 且重新打开仍是 dark、
`remember=false` 不写且重新打开回到 light、`<head>` 内存在防闪脚本、`<html>` 带 `data-theme`。

另外 `compare.py` 里也加了 4 项自动播放对照（两边都 `autoStart`，含参考实现的 `autoStartDelay = 0.8s`）：
播放按钮存在、载入即播放、`P` 暂停、暂停后不再前进。

## S5 专项检查（交互 + 触摸 + 回退）

```bash
python3 bench/decks/build_s5_deck.py      # 3 页：点击聚焦 / goto / 折叠 + 交互态
cd src && cargo run --bin hppt-export -- ../bench/build/s5.hppt.json ../bench/build/s5.export.html && cd ..
python3 bench/check_s5.py           # 31 项断言 → bench/reports/report-s5.md
```

覆盖：点卡片文字 → focusGroup 两个元素一起 `.active`、其它卡片淡化 `.34`、再点取消；
`goto` 跳页；折叠展开/收起 + 文案切换；`:hover` / `.active` / `transition` 落到 CSS 并生效；
**#12 左区点击回退 / 右区前进**；**#11 触摸滑动**（≥56px 翻页、小距离不动）。

`compare.py` 也新增了 2 项对照（左 32% 回退 / 右区前进），共 26 项。

## 点击顺序 + hover（interact deck）

`bench/decks/build_interact_deck.py` 生成 6 页（s1/s2/s3/s6/s4/s5）：

```bash
python3 bench/decks/build_interact_deck.py   # → bench/feature/interaction/interact.hppt.json
cd src && cargo run --bin hppt-export -- ../bench/feature/interaction/interact.hppt.json ../bench/feature/interaction/interact.export.html && cd ..
python3 bench/checks/check_interact.py       # 52 项断言 → bench/reports/report-interact.md
```

覆盖：reveal 点击顺序（`stepEffect` 交替 fade-up/fade/none）、focus 点击顺序（逐组高亮、其余淡化 .34）、
4 种 hover + 文字 hover 落到 CSS、`hoverGroup`（`:has()` 整组联动）与 `pointer-events:none` 穿透、
卡片点击联动（同 `focusGroup` 的底 + 文字一起 `.active`）、以及 `autoplay.slides.s5.order=[3,1,2]`
对播放顺序与间隔的真实影响。当前 **52 / 52**。

## 桌面流程回归（app/check_flow.py）

```bash
python3 bench/app/check_flow.py     # 不在 run_all 里：需要 --features driver 起真实窗口，比较慢
```

走「① 概要 → ② 工程 → ③ 预览导出」全链路（阶段条/画布工具栏/菜单新建/生成演示落盘/预览导出/返回编辑），
断言关键控件与 `decks/*.hppt.json` 产物。

## 图片元素（check_image.py）

```bash
python3 bench/checks/check_image.py   # → bench/reports/report-image.md（24/24）
```

图片基准 deck 三页：带透明的 PNG、**含 `<script>alert()</script>` 的 SVG**、2 帧 GIF（另有同图复用 5 次、
`data:` 内联形态、以及用 `hppt-export --no-validate` 导出的「悬空 asset」坏数据版 + 4MB 噪声图性能版）。

它挡的是这几类问题：

- **导出必须是单文件**：所有 `img.src` 都以 `data:` 开头（没有外链 / 磁盘路径）
- **A1 安全**：含脚本的 SVG 走 `<img>` 不执行（把导出 HTML `document.write` 进 iframe，写之前劫持 `alert`；
  页面里 `<svg>` 元素数 = 0 —— 绝不把 SVG 内容内联进 DOM）
- **A3 渲染**：`object-fit` 三态落计算样式、`pointer-events:none`、`draggable=false`、圆角落到 img
- **兜底**：悬空 asset 渲染成占位框（不空白不崩），其它图片照常
- **编辑态等比**：角柄拖拽默认等比（误差 < 1%）、按 Shift 放开、边柄只改单边
- **A2 性能**：一页含 4MB 图，`apply()` 20 次 P95 < 150ms（单独一趟 Chrome，不开虚拟时钟，实测 19.6–53ms）
- **动画 SVG（SMIL）**：`image-anim.hppt.json` 单独一基准 —— 断言它**内联成 `<svg>`**（不是 `<img>`）、
  内部 id 加了 `e-{元素id}-` 前缀、按 `fit` 写了 `preserveAspectRatio`、`pointer-events:none`、`alt` 变 `aria-label`，
  以及**直接打开导出件在两个时间点截图，画面必须变**（SMIL 真的在播）。为什么必须内联：
  WebKit 在 URL 加载的文档里不播 `<img>` 里的 SMIL（③ 预览就是 URL 加载的文档）

桌面侧另有 `bench/app/check_image_ui.py`（5 项：`＋元素 ▾ → 图片…`、活面板「加元素」行的图片按钮）。

## 逐页还原（S7）

`bench/build/reference.hppt.json` 是「参考样例 → 我们的 schema」的完整还原（25 页 / 324 元素）：

```bash
python3 bench/extract/extract_reference.py /tmp/ref-slide.html   # 抽 25 页结构+文本 → reference.json
python3 bench/decks/build_reference_deck.py                    # → reference.hppt.json
cd src && cargo run --bin hppt-export -- ../bench/build/reference.hppt.json ../bench/build/reference.export.html && cd ..
python3 bench/checks/compare_pages.py                           # → report-pages.md + pages/pNN-side.png
```

当前：**文本覆盖 100%（25/25 页）**、平均差异像素 2.6%。配方与 schema 增补见
[`reference-schema.md`](./reference-schema.md)。

## 编辑层检查（预览壳）

```bash
python3 bench/checks/check_edit.py      # 6 项：适应窗口/100%/150%/回退 拖拽 + 滚轮平移 + 选中自动入视野
```

用 `hppt-export --preview <deck> <out.html> [slide]` 导出**预览壳**（页内编辑层），注入 `window.ipc` 桩后
在 Chrome 里派发真实的 `mousedown/mousemove/mouseup`，校验「拖动位移 = 屏幕位移 ÷ 当前缩放」、
发出的 `frame` IPC、以及缩放后的平移与自动入场。

## 已知不对比的部分

| 差异 | 说明 |
| --- | --- |
| 视觉排版 | 参考是流式布局 + `clamp()` 字号；我们是 1280×720 绝对画布（PPT 语义）。只保证结构/行为一致，不追求像素一致 |
| 自动播放细节 | 参考的键盘翻页不停播放、我们的停（有意差异）；参考 `focus` 按 `.item/.metric` 取卡片，我们按 `data-focusable` / `data-group` |
| 元素级交互 | S5 用自检（`check_s5.py`）而不是与参考对照：参考的卡片是 DOM 容器（父子），我们扁平模型靠 `focusGroup` |
| 元素级交互（点卡片聚焦、表格行高亮、折叠） | 属 S5 |
| 触摸滑动、左 32% 点击回退 | 导出壳 JS 还没加（S1 只做 chrome 与键位） |

## 文件一览

| 文件 | 说明 |
| --- | --- |
| `extract/extract_reference.py` | 参考 HTML → `build/reference.json`（结构/文本/两套主题变量） |
| `build/reference.json` | 抽出来的 25 页结构元数据（中间产物，忽略） |
| `decks/build_bench_deck.py` | `build/reference.json` → `build/bench.hppt.json`（S1 结构保真基准） |
| `decks/build_reference_deck.py` | → `build/reference.hppt.json`（25 页逐页还原） |
| `decks/build_steps_deck.py` | → `build/steps.hppt.json`（S2 步骤/过渡） |
| `decks/build_s5_deck.py` | → `build/s5.hppt.json`（S5 交互） |
| `decks/build_interact_deck.py` | → `feature/interaction/interact.hppt.json`（点击顺序 + hover，6 页） |
| `checks/compare.py` | S1 探针 + 26 项对照 → `reports/report.md` |
| `checks/compare_pages.py` | S7 逐页文本覆盖 + 像素差异 → `reports/report-pages.md` + `build/pages/` |
| `feature/README.md` | feature 目录约定（功能样例 + 导出 HTML + 功能说明）与索引 |
| `feature/interaction/` | interact 的功能样例 deck + 导出 HTML + 功能说明（**纳入 git**，run_all 重写） |
| `checks/check_*.py` | 各专项自检（步骤/自动播放/主题/交互/点击顺序/留边/目录/chrome/goto/外观/编辑层） |
| `app/check_flow.py` | GPUI 桌面「概要→工程→预览导出」驱动回归（**手动跑**，需 `--features driver`） |
| `app/check_image_ui.py` | 图片元素的桌面 UI 冒烟（`＋元素 ▾ → 图片…`、面板「加元素」行） |
| `decks/build_image_deck.py` | 图片基准 deck（png / 含脚本的 svg / gif + 悬空版 + 4MB 性能版） |
| `checks/check_image.py` | 图片元素自检（单文件 / A1 不执行脚本 / object-fit / 等比缩放 / A2 性能） |
| `reports/report*.md` | 最近一次各检查报告（纳入 git） |

### 目录面板（只列章节 · 编号 = 章节号 + 滚动）`check_outline.py`

导出 HTML 的 `#outline`（左下角 ☰ 目录）在条目多于视口时的滚动行为，25 页与 60 页各一组、每组 8 条：

```bash
python3 bench/checks/check_outline.py     # → bench/reports/report-outline.md（16/16）
```

校验：`#outline` 的 `overflow-y:auto`、`scrollHeight > clientHeight`、面板能滚到底且最后一项可见、
打开时当前页 `li.on` 自动滚进视野；同时**所有阶段**（目录关/开/滚完）`documentElement.scrollWidth/Height == 视口`
——即网页整体不出现滚动条。

### chrome 与参考对齐 `check_chrome.py`

拿 `fixtures/reference-slide.html` 当基准，逐项比对导出件的 charset：

| 组 | 内容 |
| --- | --- |
| 文案与几何 | hint 文案、hint/nav/counter/theme-btn/outline-btn 的 rect、圆点直径、进度条填充占比 + 轨道整宽 |
| 计算样式 | nav 按钮字号/内边距/圆角、hint 字号/blur/nowrap、目录面板背景/居中/z/max-width、li 字号、h3 字号字重色 |
| 提示条时序 | 300 / 900 / 5600ms 的 class + opacity（关掉 transition 采样） |
| 标题渐变 | 尾段 40px 笔画平均色偏紫（B 明显高于 G）且接近参考 |

```bash
python3 bench/checks/check_chrome.py      # → bench/reports/report-chrome.md（19/19）
```

### 目录页 goto 跳转 `check_goto.py`

第 3 页（目录）每个条目点下去，落点必须是**同名的 section 页**，计数器显示落点页码；顺带验证目录抽屉（O）点第 3 项落在第 3 页。

```bash
python3 bench/checks/check_goto.py     # → bench/reports/report-goto.md（7/7）
```

它挡的是一个真实 bug：参考 HTML 的 `data-goto` 是 **0 基页下标**，我们模型里是 slide id（1 基 `s1`…`s25`），
提取脚本写成 `f"s{goto}"` → 6 个条目全偏一页（点「02 核心机制」落到第 6 页「差异化定位」）。见 `build_reference_deck.py`。

### 外观方案 `check_scheme.py`

`theme.schemes`（配色 P1 + 命名样式覆盖 P2 + 亮色独立盘 + `design` 约束 + 标题渐变走查）的行为检查，52 项：

```bash
python3 bench/checks/check_scheme.py     # → bench/reports/report-scheme.md（25/25）
```

- 方案清单 = `["dark","light","jbf-blue","jbf-dark"]`，载入 `data-theme = theme.mode`
- `T` 键在当前 `window.__schemes` 里循环一圈
- 每套方案的 `--bg/--fg/--accent/--muted` 解析值
- 科技蓝白的样式覆盖：标题渐变→纯色、卡片圆角 6px、去毛玻璃、正文字体含 Microsoft YaHei；暗色仍是渐变
