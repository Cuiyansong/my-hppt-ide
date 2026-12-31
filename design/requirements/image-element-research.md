# 调研：图片元素（格式支持 / 存储 / 体积与安全）

- **类型**：需求 + 技术调研（先定「存哪、怎么渲染、允不允许」，再写实现清单）
- **状态**：📝 调研结论（**Q1–Q4 已于 2026-12-31 拍板**，见 §9；4 条假设待在 P0 做最小原型验证，见 §8）
- **范围**：`src/src/{model,render,store,main}.rs`、`docs/deck.schema.json` + `docs/deck-schema.md`、导出单文件 HTML、② 阶段 AI 上下文
- **相关**：`design/requirements/ppt-editor-feature-research.md`（§2 已把「插入/拖入/粘贴、裁剪、等比、替换」列 P0）、`design/requirements/shape-drawing-research.md`（§2 的 C6 明确「图片另开一篇」——就是本文）、`design/requirements/assumption-validation.md`（A4：导出与预览 0 像素差，已验证 base64 内联可行）
- **设计文档**：`design/designs/image-element-design.md` · **实施清单**：`design/plan/image-element-tasks.md`

**一句话结论**：**新增第四种元素 `Props::Image`（`<img>` + `object-fit`）；图片字节直接进 `deck.hppt.json` 的顶层 `deck.assets` 表（`hash16 → data:` URI），元素用 `src: "asset:<hash16>"` 引用**（`src: "data:…"` 也合法，见 Q3）。工程始终是**单文件**：搬移/发送不丢图、导出天然单文件、渲染签名不用改；喂给大模型时**整张 `deck.assets` 表被结构性剔除**（不靠正则扫 base64）；SVG 一律走 `<img>` 沙箱（不内联 DOM），安全面比「内联 SVG 图形」小一个量级。

---

## 1. 现状（代码事实，先对齐起点）

| 事实 | 位置 | 对方案的意义 |
| --- | --- | --- |
| 元素只有 3 类：`Text` / `Shape { fill, radius }` / `Table` | `model.rs:997`（`Props`） | 图片要新增第 4 个 variant（tag=`"image"`），`validate()` 加分支 |
| 元素 DOM 是绝对定位 div：`.el.el-{kind}.e-{id}`，几何写在 `.e-*` 的 `left/top/width/height` | `render.rs:437`（`props_decls`）、`:561`（`element_div`） | 图片 = div 里塞一个 `<img>`，**拖拽 / 缩放 / 旋转 / 吸附 / 层级 / 步骤 / 折叠 / 点击行为 100% 复用** |
| `slide_html()` 一份渲染供 预览壳 + 编辑壳 + 导出件 三处共用 | `render.rs:655`、`:1502`、`:2134` | 只要进 `slide_html`，「预览=导出=编辑」由构造保证（A4 已验证） |
| 编辑壳首屏用 `with_html(shell)`（**没有 base URL**）；之后每次更新写临时文件 `hppt-ide-webview-N.html`（`file://` 指向系统 temp 目录）再 `load_url` | `main.rs:244`、`main.rs:1756` | ⚠️ **相对路径在编辑壳里根本解析不到**（temp 目录里没有 `assets/`）→ 这是「图片字节必须自包含（`data:` URI）」的硬原因；反过来，字节进了 `deck` 之后 **`render` 的签名一处都不用改** |
| `Element.style` 的白名单含 `background-image` / `clip-path` / `filter` / `opacity`，但 `valid_style_value` **禁 `url(`** | `model.rs:956`、`model.rs:2492` | 图片**不能**靠 `style.background-image:url(...)` 实现（要放宽校验，等于开口子）→ 必须走类型化 `Props::Image` |
| 缩放是 `.stage` 上的 `transform:translate(..) scale(var(--k))` | `render.rs:1329`、`:1746` | 矢量（SVG）无损；位图放大会糊（只能如实记录，见 §7） |
| 导出是**单文件 HTML**，无外链、无 CDN（产品卖点） | `render.rs:2134` | 与「字节装进 `deck`」天然一致；外链 URL 一律不支持 |
| `esc()` 只转 `& < >`，**不转双引号** | `render.rs:8` | `alt` 属性要新增 `esc_attr()`（否则 `alt="a"b"` 会破属性）——实现必改点 |
| 元素级 `frame.rot` 走 `transform:rotate()` | `render.rs:437` 附近 | 图片跟着旋转，零改动 |
| 编辑器拖拽 / 八柄缩放全在 `IDE_JS`（`beginDrag` / `onMove` / `onUp`）；**拖动期间只改 inline style，`mouseup` 才 `post({type:'frame'})` 回 Rust 重渲染** | `render.rs:1362`、`:1377`、`:1424` | 位置/大小已有实现；图片只需加「角柄默认等比」一条分支。**「拖动期间不重渲染」也顺带解释了为什么大 base64 不拖慢拖动**（见 §5） |
| 数值改几何：下方面板已有 `X / Y / W / H` 四个输入 | `main.rs:4473`（`render_console`） | 图片位置/大小的精确输入不用新建面板，接到同一处 |
| 原生文件选择器已有：`cx.prompt_for_paths(...)` | `main.rs:1615`、`:2126`、`:2339`、`:2889` | 「插入图片…」直接复用，无需引第三方对话框库 |
| 依赖只有 `serde/serde_json/wry/async-channel/gpui-*` | `Cargo.toml` | 需要新增 `base64`（编解码）+ `sha2`（内容哈希去重），都是纯 Rust、无 build script |
| AI 改稿走 ops（`set_element` / `add_element` …） | `main.rs:5640`（`apply_one_op`）、`main.rs:5359`（`OPS_GUIDE`） | 图片要能在 ops 里被引用/新增，且**不能**让模型把 base64 写进回复（上下文剔除 `deck.assets` + ops 只认 `asset:<hash>`） |
| AI 上下文有硬上限 `CHAT_CONTEXT_MAX_CHARS = 160_000` | `main.rs:5114` | 一张 5MB 图的 base64 是 6.4MB 字符 → 泄进上下文就必然爆。必须结构性剔除 |
| 概要 → 工程是「整体重生」 | `main.rs:2551`（`generate_deck_now`） | 重生会丢图片元素 → 属于必须写明的已知限制 |

---

## 2. 需求拆解（能力清单与优先级）

| # | 能力 | 例 | 难度 | 优先级 |
| --- | --- | --- | --- | --- |
| I1 | **插入图片** | 从本机选 PNG/JPG/GIF/SVG/WebP 放进当前页 | 中 | **P0** |
| I2 | **多格式支持** | 见 §3 矩阵：png / jpg·jpeg / gif / svg 必做，webp 其次 | 低（白名单+魔数嗅探） | **P0** |
| I3 | **调整大小** | 八柄拖拽（角柄等比）、`W`/`H` 数值输入、适应画布 | 低（已具备，加等比锁） | **P0** |
| I4 | **调整位置** | 拖拽 + 吸附参考线、`X`/`Y` 输入、旋转（`frame.rot`） | 低（全部已有） | **P0** |
| I5 | **裁切模式** | `object-fit`: 适应 `contain` / 填充 `cover` / 拉伸 `fill` | 低 | **P0** |
| I6 | **圆角** | `radius`（与 `Shape` 同名同义）或 `style.border-radius` | 低 | P1 |
| I7 | **替换图片** | 换文件但保留位置/尺寸/模式 | 低 | P1 |
| I8 | **还原原始比例** | 用 `nat` 原始像素把 `h` 拉回等比 | 低 | P1 |
| I9 | **拖入 / 粘贴剪贴板** | 从 Finder 拖文件到画布、⌘V 贴截图 | 中（依赖 wry 的拖放/剪贴板通道） | P2 |
| I10 | **源图裁剪（crop）** | 只显示图的一部分，可拖动取景 | 中（`clip-path` 已白名单，但要有取景 UI） | P2 |
| I11 | **整页背景图** | 幻灯片级背景（`slide` 级而非元素级） | 中（要动 `slide` 模型） | P3 |
| I12 | **图片压缩 / 转码** | 导入时降采样到 2x 显示尺寸、转 WebP | 高（要引 `image` crate，体积 +编译时间） | P3（明确不做） |
| I13 | **远程 URL 图片** | `https://…` 直接引用 | — | ❌ 不做（破坏单文件导出与离线） |

**范围建议**：本次设计覆盖 **I1–I8（P0/P1）**，为 I9/I10 预留字段与代码位置，**I13 明确拒绝**。

---

## 3. 格式支持矩阵

`<img src="data:…">` 的能力取决于 WebKit（macOS WKWebView / Safari 内核），实测口径以 `bench/checks/check_image.py` 为准。

| 格式 | 扩展名 | 魔数（嗅探用） | 透明 | 动画 | 矢量 | `<img>` 支持 | 结论 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PNG | `.png` | `89 50 4E 47 0D 0A 1A 0A` | ✔ | ✗ | ✗ | ✔ 全平台 | **P0 支持** |
| JPEG | `.jpg` / `.jpeg` | `FF D8 FF` | ✗ | ✗ | ✗ | ✔ | **P0 支持** |
| GIF | `.gif` | `GIF87a` / `GIF89a` | ✔（1-bit） | ✔ 原生循环 | ✗ | ✔ | **P0 支持**（动画不可暂停，见 §7） |
| SVG | `.svg` | 文本以 `<svg` 或 `<?xml` 开头 | ✔ | ✗（`<img>` 内不跑脚本） | ✔ 无损缩放 | ✔ | **P0 支持**（只走 `<img>`，见 §6） |
| WebP | `.webp` | `RIFF….WEBP` | ✔ | ✔ | ✗ | ✔ Safari 14+ | **P0 支持**（失败时降级占位） |
| AVIF | `.avif` | `ftypavif` / `ftypavis` | ✔ | ✗ | ✗ | Safari 16+ | P1（同流程，白名单加一行） |
| BMP | `.bmp` | `BM` | ✗ | ✗ | ✗ | ✔ | P1（体积大，不推荐） |
| ICO | `.ico` | `00 00 01 00` | ✔ | ✗ | — | 部分 | ❌ 不做 |
| TIFF / PSD / HEIC | — | — | — | — | — | ✗ | ❌ 拒绝并提示「请先转成 PNG」 |
| 远程 URL | — | — | — | — | — | — | ❌ **不做**（破坏单文件导出） |

**两条实现要求**：

1. **扩展名与魔数双校验** —— 只看扩展名会被「改名成 .png 的 SVG/HTML」绕过。魔数不符直接拒绝并给出「文件名像 PNG，但内容不是」的提示。
2. **SVG 额外检查** —— 拒绝含 `<!ENTITY`（XXE）或 `<script` 的文件；按 §6 的沙箱语义，这两条是纵深防御而非唯一防线。

### 3.1 mime 从哪来（内联后没有扩展名了）

字节进 `deck.assets` 后，`src` 只剩 `asset:<hash16>`，**扩展名信息丢了**。两种做法：

| 做法 | 说明 | 结论 |
| --- | --- | --- |
| `deck.assets` 的值就是完整 `data:<mime>;base64,…` | mime 前缀是 data URI 自带的，零额外字段 | **采用** |
| 另存 `{mime, bytes}` 结构 | 多一层结构，schema 更啰嗦 | ✗ |

⇒ `deck.assets: { "<hash16>": "data:image/png;base64,…" }`，**值本身就是可直接进 `<img src>` 的完整 data URI**；导入时由嗅探结果拼前缀。

---

## 4. 存储方案对比与结论（Q1 已拍板：进 JSON）

图片字节放哪，决定了：工程是否还是单文件、可读性、去重、上下文安全。

### 方案 A′：**顶层 `deck.assets` 表 + 元素用 `asset:<hash>` 引用**（✅ 采用）

```jsonc
{
  "version": "0.1.0",
  "assets": {
    "9f2c1a4b7d0e5f38": "data:image/png;base64,iVBORw0KGgo…"
  },
  "slides": [{
    "id": "s1",
    "elements": [{
      "id": "s1-x1",
      "frame": { "x": 320, "y": 180, "w": 640, "h": 360, "rot": 0 },
      "props": { "type": "image", "src": "asset:9f2c1a4b7d0e5f38", "alt": "架构图", "fit": "contain", "radius": 0, "pos": "50% 50%", "nat": [1600, 900] }
    }]
  }]
}
```

| 维度 | 表现 |
| --- | --- |
| 工程形态 | **单文件**：搬移 / 发邮件 / 交 PR 只拷 `.hppt.json`，不会丢图（Q1 的核心理由） |
| 导出 | 天然单文件，`export_document_with_scheme` **零改动** |
| 渲染 | 只需 `deck.assets.get(hash)` 查表，**不读盘、无解析器、签名不改**（`slide_html(deck, slide)` 原样） |
| 去重 | 同图插 5 次 → **1 条** assets 记录（内容哈希天然合并） |
| 上下文 | 喂模型前**直接跳过 `deck.assets` 字段**（结构化剔除，不靠正则）；图片元素简报只写 `asset:9f2c…` |
| 可读性 | 元素行仍是一行几十字节；只有 `assets` 表里的值很长（`save_deck` 的 pretty 会让每个值独占一行，不影响其余字段可读） |
| 改图 diff | 改一张图只重写 `assets` 里那 1 行（5 个元素引用它的行不动） |
| 孤儿资产 | 删元素后 `assets` 里会留死条目 → `save_deck` 前 `model::prune_assets()` 静默清理 |

### 方案 A（原始形态）：`src` 直接写 `data:` URI（✅ 保留为第二合法形态，Q3）

```jsonc
{ "type": "image", "src": "data:image/png;base64,iVBORw0KGgo…", "alt": "…", "fit": "contain" }
```

- 用途：手写 JSON 试效果、单测夹具、单张图无所谓复用时的最简写法。
- 代价：元素行会变得极长（git diff 里一行几 MB）；同一张图插两次就是两份。
- 与 A′ 在渲染层收敛到同一个 `<img src="data:…">`。

### 方案 B：旁挂 `.assets/` 目录（❌ Q1 否决）

```jsonc
{ "type": "image", "src": "assets/9f2c1a4b7d0e5f38.png" }
```

Q1 的决定是「工程保持单文件」，所以**不做旁挂目录**。记录一下它的代价，以免以后重新纠结：
需要渲染期读盘内联（编辑壳是 `with_html` / temp 文件，相对路径解析不到）、`slide_html` + 两个 shell 入口共 4 处签名要改、
搬工程必须连目录一起搬、还要加载期校验 + 缺失占位 + 孤儿文件清理。这些成本现在全部没有了。

### 方案 C：绝对路径 / 外链 URL（❌ 不做）

破坏单文件导出（外链不能内联、离线打不开）；绝对路径换机即失效；`https` 引入网络依赖与隐私面。
**唯一可接受的绝对路径**是「插入时的来源」，读完文件后立刻转成 data URI 进 `deck.assets`。

### 对比总表

| 维度 | A′ `deck.assets` 表（采用） | A `src` 内联 `data:`（保留） | B 旁挂目录 | C 外链 / 绝对路径 |
| --- | --- | --- | --- | --- |
| 工程单文件 | ✔ | ✔ | ✗ | ✗ |
| 导出单文件 | ✔ | ✔ | ✔（渲染期内联） | ✗ |
| 渲染签名改动 | **0** | 0 | 4 处 + 解析器 | 0（但导出破功） |
| 同图去重 | ✔ | ✗ | ✔ | — |
| 元素行可读 | ✔ | ✗（几 MB 一行） | ✔ | ✔ |
| 上下文安全 | ✔（整表剔除） | 需正则扫 `data:` | ✔ | ✔ |
| 搬移不丢图 | ✔ | ✔ | ✗（要带目录） | ✗ |
| 文件大小 | 原图 ×1.33 | ×1.33（重复计） | 原图 | — |

---

## 5. 渲染、性能与体积

### 5.1 渲染：无需解析器，只需查表

- `Props::Image.src` 两种形态统一成一个函数 `img_uri(deck, src) -> Option<&str>`：
  `asset:<hash>` → `deck.assets.get(hash)`；`data:image/…` → 原样；查不到 → `None`（渲染占位框）。
- 因此 `slide_html` / `preview_shell_with_scheme` / `export_document_with_scheme` **签名不变**，5 个调用点（`main.rs:240/1447/1781/1799/2979`）不动。这是选 A′ 最大的一笔收益。

### 5.2 性能：拖动不重渲染，所以大 base64 不卡拖动

- 拖动/缩放期间 `IDE_JS` 只改 `el.style.left/top/width/height`（`render.rs:1377`），**不发 IPC、不重渲染**；`mouseup` 才 `post({type:'frame'})` → Rust 更新模型 → 一次 `push_preview`。
- 所以「5MB 图 + 60fps 拖动」不会互相干扰：拖动期间没有字符串拷贝。**每次落点重渲染一次**，成本 = 一次 JSON→HTML（含 ~6.7MB base64 的一次切片/拼接）+ 一次 IPC。
- 仍要做的优化（P2）：`push_preview` 是整页 HTML 全量替换 `host.innerHTML`（`render.rs:1180` 附近 `apply()`）→ 带大图的页每次落点都要重解析 6.7MB 字符串。**P0 不改**（先测，见 §8 假设 A2）；若 A2 不达标，退路是「图片元素的 `src` 不进 HTML，由 `data-src` + 一段 JS 从 `window.__assets` 注入」——先不预做。

### 5.3 体积与上限（Q4 已拍板：5 MB / 12 MB）

| 项 | 数值 | 说明 |
| --- | --- | --- |
| base64 膨胀 | ×1.33 | 5MB 原图 → 6.7MB 字符 |
| 单张上限 | **5 MB（原图）** | 超过直接拒绝：「图片 8.2 MB，超过 5 MB 上限，请先压缩」 |
| 单页内联上限 | **12 MB（原图累计）** | 超过时后续图片元素渲染成占位框 + 状态栏警告（不静默产出 20MB HTML） |
| `deck.hppt.json` 体积 | 约 = 原图 ×1.33 + 文本 | 保存/加载一次全量读写；> 20MB 时状态栏提示「工程 18.4 MB，主要来自图片」 |
| 导出件体积 | 同量级 | > 10 MB 时导出后提示「建议降采样」 |
| `validate()` 单条 `src` | `data:` ≤ 8,000,000 字符 | 只用 `starts_with` + `len()` 做 O(1) 判定，不做全量解码 |

---

## 6. 安全面（比「内联 SVG 图形」小一个量级）

`shape-drawing-research.md` 里方案 B（内联 `<svg>` 到 DOM）要写一整套标签级白名单净化器。**图片不走那条路**：

| 层 | 规则 |
| --- | --- |
| 承载方式 | **静态图一律 `<img src="data:…">`**（`<img>` 里的 SVG 是 image document 模式：不执行脚本、不加载外部资源）。**例外：含 SMIL 动画的 SVG 清洗后内联** —— 实测 WebKit 不播 `<img>` 里的 SMIL（详见设计文档 §3.3 与 §6 后的补充说明）。 |
| mime 白名单 | `image/png` · `image/jpeg` · `image/gif` · `image/svg+xml` · `image/webp`（P1 加 `image/avif`） |
| `src` 形态白名单 | 只能是 `asset:<16位小写hex>` **或** `data:image/<白名单mime>;base64,<base64>`。禁止 `..`、路径、`http(s)://`、`file:`、`javascript:`、无 mime 的 `data:` |
| `assets` 表键 | `^[0-9a-f]{16}$`；值必须 `data:image/<白名单mime>;base64,` 开头且 ≤ 8MB 字符；表大小 ≤ 64 条 |
| 长度 | `alt` ≤ 200 字符；`pos` ≤ 40 字符；`src` ≤ 8MB 字符 |
| 导入时 | 扩展名 + 魔数双校验；SVG 拒 `<!ENTITY` / `<script`；空文件 / > 5MB 一律拒绝 |
| 不做的 | 不用 `background-image:url()`（不放宽 `valid_style_value`）、不做远程拉取、不解析 base64 内容做二次校验 |
| 死条目 | `prune_assets()` 保证 `assets` 里不留未引用条目、元素 `src` 不留悬空引用（`validate()` 也查） |

---

## 7. 与既有体系的接缝

| 体系 | 图片继承到什么 | 需要做什么 |
| --- | --- | --- |
| 主题变量（`--bg/--fg/--accent/…`） | **不适用**：位图是像素，不会随主题变色 | 文档写明（与 `shape-drawing-research.md` 一致）。装饰性蒙层用 `style` 的 `filter/opacity` 表达 |
| 交互（`action` / `hoverGroup` / `states` / `foldable` / `step`） | **100% 继承**：图片仍是 `.el` div | 无（`img` 上加 `pointer-events:none` 让命中落在 div 上） |
| 缩放 `--k` | 跟随 `.stage` 一起缩放 | SVG 无损；位图放大变糊（`image-rendering:auto`，不做像素化） |
| 步骤模式 `reveal/focus` | 继承（元素级 `data-step`） | 无 |
| 导出壳 / 打印 | 继承（同一份 `slide_html`） | 无 |
| `reduced-motion` / `no-anim` 闸门 | 只关 CSS 动画 | ⚠️ **GIF 动画不受 CSS 控制**，无法暂停 → 记录为已知限制（不阻断） |
| 大纲重生（`generate_deck_now`） | — | ⚠️ 重生活会丢弃图片元素（`assets` 表里的字节保留）→ 确认弹窗明示 |
| AI 上下文 | 必须**结构性剔除** base64 | `build_chat_context` 不遍历 `deck.assets`；图片简报只给 `asset:<hash>` + 尺寸；`OPS_GUIDE` 明确「不能新建图片」 |
| `save_deck` / `load_from` | 全量读写 | `save_deck` 前 `prune_assets()`；`load_from` 里 `validate()` 已查 `src` 悬空 |

---

## 8. 待验证假设（P0 期先做最小原型）

| # | 假设 | 验证方法 | 若失败的退路 |
| --- | --- | --- | --- |
| **A1** | `<img src="data:image/svg+xml;base64,…">` 能正常渲染且**不执行脚本**（带 `<script>alert(1)</script>` 的 SVG 静默不跑） | 原型页 + `bench/checks/check_image.py`：断言无 dialog + 有像素 | 改为纯栅格白名单（SVG 拒收） |
| **A2** | 4MB 图在页内时，「一次落点重渲染」（整页 HTML 12MB 替换 `innerHTML`）的延迟 < 150ms | 计时：`window.__ide.apply()` 20 次的 P95 | 退路：`assets` 不进 HTML，改 `data-src` + JS 注入（见 §5.2） |
| **A3** | `object-fit: cover/contain` + `border-radius` + `overflow:hidden` 在 WKWebView 下与导出件像素一致（A4 的延伸） | `compare_pages.py` 式像素比对（预览 vs 导出） | 用 `background-size` 组合替代 cover |
| **A4** | `nat`（原始像素）由 Rust 端解析文件头得到，PNG/JPEG/GIF/WEBP/SVG 五种都准 | 单测：5 个固定夹具 → 断言 `(w,h)` | 退回 webview 上报 `naturalWidth/Height`（加一条 IPC） |

---

## 9. 已拍板（2026-12-31）

| # | 决策点 | 结论 | 设计上的落地 |
| --- | --- | --- | --- |
| **Q1** | 图片字节存哪 | ✅ **直接进 `hppt.json`**（保持单文件）；喂大模型时过滤掉 base64 | 落成 **`deck.assets` 顶层表 + `asset:<hash>` 引用**（方案 A′，见 §4）。元素行不含 base64，过滤 = 整表跳过 |
| **Q2** | 角柄缩放默认是否等比 | ✅ **图片默认等比**（按住 Shift 放开）；普通元素仍自由（Shift 等比） | `IDE_JS.onMove` 读 `data-type="image"` 分流；面板的「锁定比例」默认开 |
| **Q3** | 是否允许 `src: "data:…"` | ✅ **允许** | `src` 两种形态（`asset:<hash>` / `data:image/…;base64,`），校验按形态分别卡 |
| **Q4** | 单张 / 单页上限 | ✅ **5 MB 原图 / 12 MB 单页内联** | `IMG_MAX_BYTES` / `IMG_PAGE_BUDGET`；超限拒绝导入 / 渲染占位 + 警告 |

Q1 的细化（`deck.assets` 表）是本文在拍板后补的一层实现结构，**理由**：单纯的「`src` 内联 data URI」会让① 同图多元素各存一份、② 元素行变成几 MB 不可读不可 diff、③ 上下文过滤只能靠「扫字符串里的 `data:`」这种脆弱手段。表 + 引用三条都解决，且**仍然是一个 JSON 文件**。若要退回「`src` 直接内联」，只需把 `img_uri()` 的查表分支去掉 —— 契约（`src` 两种形态）保持不变。

---

## 10. 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-31 | 初版调研（格式矩阵、三方案选型、安全面、4 条待验假设、4 个待拍板） |
| 2026-12-31 | **Q1–Q4 拍板**：Q1 改为「字节进 `hppt.json`、单文件、上下文滤掉 base64」→ 方案 B（旁挂目录）与 `render::Assets` 解析器、4 处签名改动**全部删除**；新增 Q1 落地细化 `deck.assets` 表 + `asset:<hash>`（方案 A′），`src` 保留 `data:` 形态（Q3）；§5.2 补「拖动期间不重渲染 → 大图不卡拖动」；§5.3 限额按 Q4 定稿 5MB/12MB |
