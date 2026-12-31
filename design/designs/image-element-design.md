# 设计：图片元素（插入 / 缩放 / 定位）

**结论先行**

> 需求与选型依据：`design/requirements/image-element-research.md`（**Q1–Q4 已于 2026-12-31 拍板**）。
> 实施清单（可勾选）：`design/plan/image-element-tasks.md`（T0.1–T3.4，21 项，按 P0–P3 分组，每期有门禁）。
> 实施状态：**✅ 已实现**（2026-12-31，19/21 项；T3.2 决定不做、T3.4 按计划另开文档；`cargo test` 80+43、`check_image.py` 24/24、`run_all.py` 全绿）。

1. **新增第 4 种元素 `Props::Image`**：`{ src, alt, fit, radius, pos, nat }`。渲染成 `.el.el-image > img`，
   几何仍走 `frame`（`x/y/w/h/rot`）——**拖动 / 八柄缩放 / 吸附 / 旋转 / 层级 / 步骤 / 折叠 / 点击行为全部零改动复用**
   （它们都挂在那层 `.el` div 上）。
2. **图片字节进 `deck.hppt.json`，工程保持单文件**（Q1）：顶层新增 `deck.assets: { "<hash16>": "data:image/png;base64,…" }`，
   元素只写 `"src": "asset:<hash16>"`。收益：搬移/发送不丢图、导出天然单文件、**渲染签名一处都不用改**（只查表）、
   同图按内容哈希天然去重、**喂大模型时整张 `deck.assets` 表被结构性剔除**（不靠正则扫 base64）。
   `src: "data:image/…;base64,…"` 也是合法形态（Q3：手写 JSON / 单测 / 单张一次性图）。
3. **不需要资产解析器、不需要改 `slide_html` / `preview_shell_with_scheme` / `export_document_with_scheme` 的签名**。
   统一由 `render::img_uri(deck, src) -> Option<&str>` 查表：`asset:` 查 `deck.assets`、`data:` 原样、
   查不到 → 渲染虚线占位框（不崩溃、不空白）。编辑壳首屏是 `with_html`（无 base URL）、更新走 temp 目录,
   所以**磁盘路径从来就不是选项**——字节进 `deck` 之后这个问题自动消失。
4. **编辑器只加三样**：① `＋元素 ▾` / 「加元素」/ 菜单 的「图片…」（原生文件选择器，可多选）；② 角柄拖拽对 `image`
   默认等比（**按住 Shift 放开**，Q2）；③ 下方面板加一块「图片」属性区（`fit` 三态 / 圆角 / ALT / 替换 / 还原比例 /
   锁定比例 / 适应画布 / 填充画布）。位置与大小直接用**已有的** `X / Y / W / H` 输入框和吸附参考线，不新建面板。
5. **安全走 `<img>` 沙箱**：`src` 只能是 `asset:<16hex>` 或 `data:image/<白名单mime>;base64,…`；
   `deck.assets` 的键值同样过白名单与长度闸门；静态图一律 `<img>`（`<img>` 里的 SVG 不跑脚本、不加载外链），
   **只有含 SMIL 动画的 SVG 会先清洗再内联**（WebKit 不播 `<img>` 里的 SMIL，见 §3.3 与变更记录）。
   不需要放宽 `valid_style_value` 的 `url(` 禁令——图片根本不用 `style.background-image`。
6. **AI 不能造图**：`OPS_GUIDE` 明确「只能把已有图片挂到别的元素上」；`set_element` 的 `src` 只接受
   已存在于 `deck.assets` 的 `asset:<hash>`；上下文里的图片简报只有 `asset:9f2c…` + 尺寸，**绝无 base64**。
7. **已知限制写清楚**：GIF 动画不受 CSS 控制、reduced-motion 下仍会动；位图放大变糊；
   「概要 → 重生工程」会丢图片元素（字节留在 `deck.assets` 里）；单张 5MB / 单页 12MB 上限（Q4）。

---

## 1. 数据模型

### 1.1 `Deck.assets`（顶层新增字段，`model.rs:22` 的 `Deck`）

```jsonc
"assets": {
  "9f2c1a4b7d0e5f38": "data:image/png;base64,iVBORw0KGgo…",
  "1b7e4c02a9d3f561": "data:image/svg+xml;base64,PHN2ZyB4bWxu…"
}
```

| 项 | 规则 |
| --- | --- |
| 类型 | `BTreeMap<String, Arc<str>>`（与 `StyleMap` 一样用 `BTreeMap`，序列化顺序稳定 → 同一份工程永远同样的 JSON）。**用 `Arc<str>` 而不是 `String`**：`commit_history` 每次把整个 `Deck` clone 一份存进 undo 栈（`main.rs:1265`，`MAX_UNDO = 20`），`String` 会把 6.7MB base64 拷 20 份（≈134MB）；`Arc<str>` 只加引用计数（`serde` 开着 `rc` feature 就能直接序列化） |
| 键 | `^[0-9a-f]{16}$`（内容 sha256 前 16 位 hex） |
| 值 | 完整 data URI：`data:image/<白名单mime>;base64,<base64>`，≤ 8,000,000 字符 |
| 条目数上限 | 64 条（超出：导入时拒绝并提示「工程里的图片太多」） |
| 空表 | `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]` → **没有图片的老工程序列化后一字不变**（零迁移） |
| 序列化 | `save_deck` 前调 `model::prune_assets(&mut deck)`：删掉未被任何 `src` 引用的条目（改图/删元素后不留死重量） |

为什么是「表 + 引用」而不是「`src` 里直接塞 data URI」（Q1 的落地细化，详见调研 §4）：

| 收益 | 说明 |
| --- | --- |
| 元素行可读 | `"src": "asset:9f2c1a4b7d0e5f38"` 只有 40 字节；改图只重写 `assets` 里那 1 行，5 个引用它的元素行不动（git diff 干净） |
| 天然去重 | 同一张图插 5 次 → 1 条 assets 记录 |
| 上下文过滤 | 「过滤掉 base64」= **不遍历 `deck.assets`**，一处开关，不用正则扫字符串 |
| 校验简单 | `src` 只需匹配 `^asset:[0-9a-f]{16}$` 并查表；不用在每一行上卡 8MB 长度 |

### 1.2 `Props::Image`（`model.rs:997` 的 `Props` 新增第 4 个 variant）

```jsonc
{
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
}
```

| 字段 | 类型 | 必填 | 默认 | 约束 | 说明 |
| --- | --- | --- | --- | --- | --- |
| `type` | `"image"` | 是 | — | 固定 | serde tag（`rename_all = "lowercase"` 自动生效） |
| `src` | string | 是 | — | 见 §6 | `asset:<16hex>`（查 `deck.assets`）或 `data:image/<mime>;base64,…` |
| `alt` | string | 否 | `""` | ≤ 200 字符 | 无障碍文本，也是占位框里的说明 |
| `fit` | enum | 否 | `"contain"` | `contain` \| `cover` \| `fill` | → CSS `object-fit` |
| `radius` | number | 否 | `0` | `0..=999` | 圆角 px（与 `Shape.radius` 同名同义；`style.border-radius` 可覆盖） |
| `pos` | string | 否 | `"50% 50%"` | ≤ 40 字符，见 §1.3 | → CSS `object-position`（`cover` 时的取景窗口） |
| `nat` | number[] | 否 | `[]` | 空或 `[w,h]` 且都 > 0 | 原始像素，仅用于「还原比例 / 等比计算」，**不参与布局**；缺省时用当前 `frame` 比例兜底 |

设计取舍：

- **不复用 `style.background-image`**：那要放宽 `valid_style_value` 的 `url(` 禁令，等于给所有元素开口子。
- **圆角放 props 而不是只靠 `style`**：`Shape` 已有 `radius`，保持「同类属性同名」；`style` 的 `border-radius` 仍可覆盖（规则顺序 `props < 类 < style`）。
- **`nat` 是可选缓存而非真相**：真相是图片字节本身；`nat` 缺失/失真时退化为「按当前 `frame` 比例」。
- **不加 `lock` 字段**：角柄等比是交互行为，不写进模型（避免「模型里有个跟 frame 打架的布尔」）。
- **不加 `name`/`bytes` 字段**：文件名信息没有保存价值（`alt` 承担说明），体积可由 `src` 长度推。

### 1.3 `pos` 的小校验

`object-position` 只允许「关键词 + 长度/百分比」组合，不做完整 CSS 解析：值为 1–2 个 token，每个匹配
`^(left|right|top|bottom|center|-?\d{1,3}(\.\d+)?(%|px)?)$`，空格分隔，总长 ≤ 40。不匹配 → `validate()` 报错
（而不是让 CSS 静默忽略）。

---

## 2. 导入（`model::import_image`）

图片**不进磁盘目录**，导入 = **读文件 → 校验 → 哈希 → 进 `deck.assets`**，纯内存操作（只读源文件）。

```rust
/// 把 `src_path` 读进 `deck.assets`，返回可用的 `src` 值（`asset:<hash16>`）
pub fn import_image(deck: &mut Deck, src_path: &Path) -> Result<ImportedImage, String>

pub struct ImportedImage {
    pub src: String,       // "asset:9f2c1a4b7d0e5f38"
    pub mime: String,      // "image/png"
    pub bytes: u64,        // 原始字节数（不是 base64 长度）
    pub w: f32,            // 原始像素（解析失败为 0）
    pub h: f32,
    pub reused: bool,      // 命中去重（表里已有同哈希）
}
```

流程：

1. `fs::read(src_path)`；空文件 / > 5 MB → `Err("图片 8.2 MB，超过 5 MB 上限，请先压缩")`。
2. **魔数嗅探** `sniff_image(&[u8]) -> Option<(&'static str /*ext*/, &'static str /*mime*/)>`（纯函数，好单测）：
   `89 50 4E 47…`→png · `FF D8 FF`→jpg · `GIF87a|GIF89a`→gif · `RIFF….WEBP`→webp · `BM`→bmp ·
   文本以 `<svg`/`<?xml` 开头且含 `<svg`→svg。**扩展名与嗅探结果不一致 → 拒绝**（「扩展名是 .png，但内容不是 PNG」）。
   SVG 额外拒 `<!ENTITY` / `<script`（大小写不敏感）。
3. `sha256(bytes)` → 前 16 位 hex → `key`。
4. `deck.assets` 已有该 key → `reused = true`，直接用（**去重**）。
5. 表已有 64 条 → `Err("工程里的图片已达 64 张上限")`。
6. 宽高解析 `image_size(&[u8], ext) -> Option<(f32, f32)>`：PNG（IHDR）· JPEG（SOF0/1/2）· GIF（逻辑屏）·
   WEBP（VP8/VP8L/VP8X）· SVG（`viewBox` 或 `width/height`）。解析不出来 → `None`（`nat` 留空，不报错）。
7. `base64::engine::general_purpose::STANDARD.encode(bytes)` → `data:<mime>;base64,<b64>` 写进 `deck.assets`。

> 依赖：`Cargo.toml` 新增 `base64 = "0.22"`、`sha2 = "0.10"`（纯 Rust，无 build script）。

**替换图片**（P1）= 再调一次 `import_image` 拿新 `src` 写进元素（旧 assets 条目由 §2.2 的剪枝处理）。

### 2.1 为什么不在导入时做压缩/转码

要引 `image` crate（编译时间 + 体积），且会改变用户提供的字节（画质/透明/动画 GIF 变静态）。**明确不做**（调研 I12）。
引导用户在外部压缩，上限拦住极端情况（5 MB）。

### 2.2 剪枝：`model::prune_assets`

```rust
/// 删掉 `deck.assets` 里未被任何元素 `src` 引用的条目，返回删掉的条数
pub fn prune_assets(deck: &mut Deck) -> usize
```

- 调用点：`save_deck`（`main.rs:1954`）序列化之前；`delete_selected` / 撤销后不单独调（保存时统一收）。
- 只认 `src: "asset:<key>"`；`data:` 形态不经表，天然不受影响。
- **不做**「悬空引用」修复（那是 `validate()` 的错，要让用户看见）。

---

## 3. 渲染

### 3.1 CSS（追加进 `BASE_CSS`，`render.rs:377`）

```css
.el-image{overflow:hidden;}
.el-image>img{width:100%;height:100%;display:block;border-radius:inherit;
  object-fit:var(--img-fit,contain);object-position:var(--img-pos,50% 50%);
  pointer-events:none;user-select:none;-webkit-user-drag:none;}
.el-image-miss{display:flex;align-items:center;justify-content:center;
  border:1px dashed var(--line,rgba(148,163,184,.45));border-radius:inherit;
  color:var(--muted,#94a3b8);font:12px/1.4 var(--font-body,sans-serif);text-align:center;padding:8px;}
```

要点：

- **`img` 上 `pointer-events:none`** → 命中/悬停/点击落在 `.el` div 上，`action`/`hoverGroup`/`states` 照旧生效（`IDE_JS` 的 `closest('.el')` 也照旧）。
- **`-webkit-user-drag:none` + HTML 上 `draggable="false"`** → 否则在 webview 里按住图片会触发原生 HTML5 拖拽，把 `mousedown` 拖动手势打断。
- `border-radius:inherit` + `overflow:hidden` 让圆角裁到 `img` 上。
- 每元素只需两个 CSS 变量（`--img-fit` / `--img-pos`）→ **不用为图片生成新规则**。

### 3.2 `props_decls`（`render.rs:437`）新增分支

```rust
Props::Image { fit, radius, pos, .. } => decl.push_str(&format!(
    "border-radius:{}px;--img-fit:{};--img-pos:{};", n(*radius), fit, pos)),
```

（几何 `left/top/width/height` + `rot` 的 `transform` 由函数开头统一输出，图片不用重复写。）

### 3.3 查表函数 + `element_div`（`render.rs:561`）

```rust
/// `asset:<hash>` → `deck.assets[hash]`；`data:image/…` → 原样；其他 → None
fn img_uri<'a>(deck: &'a Deck, src: &str) -> Option<&'a str>
```

```rust
Props::Image { src, alt, .. } => match img_uri(deck, src) {
    Some(uri) => ("el-image", "image", format!(
        "<img src=\"{}\" alt=\"{}\" draggable=\"false\" decoding=\"async\">", uri, esc_attr(alt))),
    None => ("el-image", "image", format!(
        "<div class=\"el-image-miss\">图片缺失：{}</div>", esc_attr(alt))),
}
```

- **新增 `esc_attr()`**（`render.rs:8` 附近）：`esc()` 只转 `& < >`，属性值必须再转 `"` → `&quot;`、`'` → `&#39;`。
  `alt` 与占位文案都走它（单测直接断言 `alt="a\"b"` 的输出）。
- `element_div` 需要 `&Deck`（现在是 `(&Element, fold_by, extra_class)`）→ 加第 1 个参数 `deck: &Deck`；
  唯一调用点是 `slide_html`（`render.rs:655`），它有 `deck` → **三个 shell 入口与 5 个调用点签名全不变**。
- **静态 SVG / 位图照旧走 `<img>`**；**含 SMIL 动画的 SVG 例外 → 清洗后内联 `<svg>`**：
  WebKit 在 URL 加载的文档（= ③ 预览）里不播 `<img>` 里的 SMIL，内联后才动。
  清洗（`image::svg_inline_is_safe`）：拒 `<script>` / `<foreignObject>` / `<iframe` / `<style` / `on*=` /
  `javascript:` / 外链；不过就退回 `<img>`。`image::inline_svg` 还会给内部 `id` 与 `url(#…)` / `href="#…"`
  加 `e-{元素id}-` 前缀、按 `fit` 写 `preserveAspectRatio`（meet/slice/none）、`alt` → `role="img" aria-label`。
  CSS 新增 `.el-image>svg{width:100%!important;height:100%!important;display:block;pointer-events:none}`。

### 3.4 三个 shell 的一致性

预览壳 / 编辑壳 / 导出件都调 `slide_html(deck, slide)` → 图片在三处**同一个字节序列**（A4 的保证继续成立）。
`img_uri` 是 `BTreeMap` 查表（O(log n) 次字符串比较），无 I/O、无缓存需求。

### 3.5 体积优化（P2，可选，默认关）

同一 `asset:<hash>` 被 N 个元素引用时，导出件里会有 N 份 base64。**P0 接受**（简单、可靠、`alt`/打印语义正常）。
P2 可做：`export_document_with_scheme` 里统计「被引用 ≥ 2 次的 key」，把它的 data URI 提成 `<style>` 里一条
`.img-<hash>{background-image:url("data:…");background-size:100% 100%;background-repeat:no-repeat}`，
对应元素输出 `<i class="img-<hash>"></i>`。**默认关闭**（会失去 `<img>` 的 `alt` / 打印 / `object-fit` 语义），
只在「导出件 > 10 MB」时于状态栏提示「可开启图片去重导出」。

---

## 4. 编辑器交互

### 4.1 插入（P0）

**入口（三处，同一个 Action `AddImageElement`）**：

| 位置 | 现状 | 改动 |
| --- | --- | --- |
| 画布工具栏 `＋元素 ▾` | 只有「文本」「形状」（`main.rs:4820` 附近） | 加「图片…」`⌘⇧I` |
| 下方面板 `加元素` 行 | 「文本」「矩形」两个按钮（`main.rs:4155`） | 加第三个「图片」按钮（`IconName::Image`） |
| 菜单栏 文件 | — | 加「插入图片…」 |

**流程**：

1. `cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("插入图片") })`
   （复用 `main.rs:2126` 的写法）。
2. 逐个 `model::import_image(&mut self.deck, &path)`；失败 → 状态栏逐条列出原因，**成功的照常插入**。
3. `Slide::add_image(src, nat)`：初始 frame

   ```
   maxw = W * 0.6 , maxh = H * 0.6                  // 不占满整页
   k    = min(maxw / natW, maxh / natH, 1.0)        // 小图不放大（1:1 像素）
   w = round(natW * k) , h = round(natH * k)        // 下限 120px（保比例）
   x = round((W - w) / 2) , y = round((H - h) / 2)  // 居中
   ```

   算法抽成 `model::image_default_frame(nat: &[f32], deck_w: f32, deck_h: f32) -> Frame`（ops 的 `add_element` 复用同一份）。
   `nat` 缺失时退化为 `640×360`（16:9）并在状态栏提示「无法读取原始尺寸，已按 16:9 放置」。
4. 多选一次插入 N 张：第 i 张按 16px 步进错开（与 `add_text` 的错开策略一致），**一次 `commit_history`**（撤销一次全撤）。
   注意：`assets` 表随模型快照一起回滚（`commit_history` clone 整个 `Deck`），所以撤销插入后**不会留下**那条资产；
   未引用条目另有 `prune_assets` 在保存时收尾。
5. `dirty = true` → `push_preview()`；状态栏「已插入 2 张图片（共 3.1 MB）」。

### 4.2 调整大小（P0）

| 手势 | 行为 |
| --- | --- |
| 角柄（`nw/ne/se/sw`） | **图片默认等比**（对角为锚点，锁拖拽起点的 `w/h` 比）；**按住 Shift 放开比例**（Q2）。普通元素反过来：默认自由、Shift 等比 |
| 边柄（`n/e/s/w`） | 自由（只改单边）；按住 Shift 则等比（同时改另一边） |
| `W` / `H` 数值输入（下方面板） | 「锁定比例」**默认开**：改 `W` 自动改 `H = round(W * natH/natW)`（`nat` 缺失用当前 `frame` 比例）；反之亦然。关掉则互不影响 |
| 「适应画布」按钮 | `fit = contain` + frame 等比放大到画布 90%（居中） |
| 「填充画布」按钮 | `fit = cover` + frame = 整页（`0,0,W,H`） |
| 「还原比例」按钮 | 用 `nat` 把 `h = round(w * natH / natW)`（保持 `x/y/w`） |

实现：`IDE_JS.onMove`（`render.rs:1377`）在 resize 分支里读 `drag.el.getAttribute('data-type')`：
`type === 'image'` 时角柄走等比数学（先算主边，另一边反推，取更紧的一边），并支持 `e.shiftKey` 反向；边柄同理。
**`data-type="image"` 已经由 `element_div` 输出**（`data-type="{kind_name}"`），JS 侧零新属性。
「锁定比例」是 App 内的 UI 状态（`lock_aspect: bool`，默认 `true`），**不进模型、不进 deck JSON**。

### 4.3 调整位置（P0）

- 拖拽 + 吸附参考线（画布左/中/右、上/中/下、其它元素的左中右/上中下）：**完全复用**，无改动。
- `X / Y` 输入：复用（`apply_el_frame`，`main.rs:1216`）。
- 旋转：`frame.rot` 复用（现有 `set_element {"rot": -3}` op / 属性输入）。
- 微移（`move_selected`，`main.rs:1420`）复用。

### 4.4 图片属性区（P1，落在 `render_console`（`main.rs:4473`）选中元素块的尾部）

`sel.props` 是 `Image` 时追加一块：

```
image · asset:9f2c1a4b7d0e5f38 · 1600×900 · 2.4 MB
[适应][填充][拉伸]      ← fit 三态（primary = 当前）
圆角 [ 12 ]   ALT [ 系统架构示意图 ]   锁定比例 [开]
[替换…]  [还原比例]  [适应画布]  [填充画布]
```

- 「替换…」：同一选择器 → `import_image` → 只换 `src` + 更新 `nat`（`frame`/`fit`/`radius`/`alt` 全保留）→ 一次 undo 步。
- 需要新增的 `InputState`：`el_radius_input`、`el_alt_input`；选中时同步值放 `sync_inputs`（`main.rs:1548`）。
- `render_console` 的 `kind` match（`:4476`）与 `render_selection`（`:4421`）要补 `Props::Image` 分支（否则编译不过）。

### 4.5 其它交互细节

- **选中态 overlay**（`drawSelection`，`render.rs:1194`）用 `offsetLeft/offsetWidth` —— 图片 div 正常，零改动。
- **`info()`**（`render.rs:1263`）返回 `text` 字段；图片取 `alt` 前 24 字。
- **撤销/重做**：图片插入 / 替换 / 改 frame 都走既有 `commit_history`（`main.rs:1265`）；`assets` 表随模型快照一起回滚。
- **大纲重生**：`generate_deck_now`（`main.rs:2551`）会重建 slides → 图片元素丢失，但 `deck.assets` 里的字节**保留**
  （剪枝只删「未被引用」的条目，而重生的新工程里同样未被引用 → 会在下次保存时被剪掉）。
  确认弹窗文案加一句「⚠️ 重新生成会丢弃已插入的图片元素」。**不回填**（回填等于让大纲决定图片位置，语义不清）。

---

## 5. AI / ops 接入（P1）

### 5.1 上下文：**结构性剔除 base64**

- `build_chat_context`（`main.rs:7329`）**不遍历 `deck.assets`**；新增一段【可用图片】：

  ```
  【可用图片】
  - asset:9f2c1a4b7d0e5f38  png  1600×900  2.4 MB   （用于 s1-x1, s3-x2）
  - asset:1b7e4c02a9d3f561  svg  480×480   3 KB
  ```

  最多 30 条；**任何情况下都不出现 `data:image`、base64 片段、或值的长度**。
- `element_brief`（`main.rs:5160`）：`type=image src=asset:9f2c… fit=contain nat=1600×900`。
- 新增一个防呆：`build_messages`（`main.rs:7416`）组装完后做一次自检——上下文里出现 `base64,` 就丢弃该段
  （**兜底断言**，正常路径不该触发；触发即说明某处忘了过滤）。

### 5.2 ops

```jsonc
{"op":"set_element","id":"s1-x3","fit":"cover","radius":12,"alt":"架构图","pos":"50% 30%"}
```

| op | 规则 |
| --- | --- |
| `set_element` | 接 `alt` / `fit` / `radius` / `pos`；**`src` 只接受已存在于 `deck.assets` 的 `asset:<hash>`**（`src` 传别的 → op 报错跳过，进 `skipped`） |
| `set_element`（复用已有图） | `{"op":"set_element","id":"s2-x1","src":"asset:9f2c…"}` → 把那张图挂到另一个元素上（**这是 AI 唯一能"新增图片"的方式**） |
| `add_element` | `type: "image"` + 必须给 `src`（`asset:` 且存在）；`w/h` 缺省用 `model::image_default_frame`；`alt`/`fit` 可选 |

**不接受**：`data:` 形态（模型不该输出 base64）、任意路径、URL。`OPS_GUIDE` 写明：

```
- {"op":"set_element","id":"s1-x3","fit":"cover","radius":12,"alt":"架构图"}   图片属性（fit: contain|cover|fill）
- {"op":"set_element","id":"s2-x1","src":"asset:<已有哈希>"}   把已有图片挂到另一个元素（src 只能引用【可用图片】里的哈希）
- {"op":"add_element","slide":"s1","type":"image","src":"asset:<已有哈希>","x":600,"y":200,"w":420,"h":280}
  ⚠️ 不能新建图片 / 不能输出 base64 / 不能用路径或 URL
```

---

## 6. 校验与降级

| 场景 | 行为 |
| --- | --- |
| `validate()` · `src` | `^asset:[0-9a-f]{16}$` 且**必须在 `deck.assets` 里**（悬空引用 = 错误）；或 `^data:image/(png|jpeg|gif|svg\+xml|webp);base64,` 且长度 ≤ 8,000,000 |
| `validate()` · `assets` | 键 `^[0-9a-f]{16}$`；值必须是白名单 mime 的 `data:image/<mime>;base64,` 且 ≤ 8,000,000 字符；条目 ≤ 64 |
| `validate()` · 其它 | `fit ∈ IMG_FITS`；`radius ∈ 0..=999`；`pos` 走 §1.3；`alt ≤ 200` 字符；`nat` 空或 `[w,h]` 且都 > 0 |
| `validate()` 不做 | 不解码 base64 验内容、不验哈希是否等于内容（那要 5MB 哈希，每次保存都算不划算） |
| 单页内联超 12 MB（Q4） | `slide_html` 里按页累计 `src` 长度，超预算的后续图片渲染成 `el-image-miss`（「图片过大」）+ 状态栏警告 |
| `src` 查不到（悬空 / 损坏） | 渲染成 `el-image-miss` 占位框（虚线框 + 说明），**不崩、不空白** |
| 导入被拒（格式 / 大小 / 魔数不符 / 表满） | 状态栏 + toast 说明原因，不插入元素、不写 `assets` |
| WebP/AVIF 在旧内核不支持 | `<img>` 显示 `alt` 兜底（浏览器自身行为），不额外处理 |

`validate()` 拒绝保存与导出（与现有口径一致）。

---

## 7. 兼容与迁移

- **老工程零迁移**：`assets` 字段 `skip_serializing_if = is_empty` → 没有图片的工程序列化结果**一字不变**；
  `DECK_VERSION` 仍 `0.1.0`（新增 variant 与可选顶层字段都是向后兼容）。
- 向前兼容不成立：老二进制读到 `image` 元素或 `assets` 字段会 serde 反序列化失败（报错退出）——可接受。
- `docs/deck.schema.json`：`$defs.ImageProps` + `Props.oneOf` 追加一项 + 根级 `assets` 属性。
- `docs/deck-schema.md`：§2.4 标题改「四种元素类型」并补 `image`；新增 `§2.18 图片元素与内联资产表`
  （`deck.assets` + `src` 两种形态 + 校验 + 上下文剔除 + 上限）；§3 校验规则补 `image`/`assets`；§9 删掉 `image` 一行。
- `src/README.md`：说明工程仍是单文件（图片以 base64 内联在 `assets` 表里），并注明「喂模型时该表会被剔除」。
- `bench/`：新增 `bench/decks/build_image_deck.py` + `bench/checks/check_image.py`（见 §9）。

---

## 8. 分阶段实施

| 期 | 主题 | 内容 | 门禁（Gate） |
| --- | --- | --- | --- |
| **P0** | 模型 + 导入 + 渲染 + 校验（无 UI） | `deck.assets` · `Props::Image` · `model::import_image`/`sniff_image`/`image_size`/`prune_assets`/`image_default_frame` · `img_uri` + `esc_attr` · CSS · `validate` · schema/文档 | `cargo test` 全过（含 8 条新单测）；手写带图 JSON → 导出 HTML 单文件且 `img.naturalWidth>0` |
| **P1** | 编辑器交互 + 属性区 + ops/上下文 | 「图片…」入口（工具栏/面板/菜单）· 多选导入 · `add_image` · 角柄等比（Shift 反向）· 锁定比例联动 `W/H` · 图片属性区 · ops + 上下文剔除 + `OPS_GUIDE` | 点「＋图片」→ 画布出现图 → 拖动/角柄等比缩放 → `W` 联动 `H` → 撤销一次回退；`cargo test` 新增 ops 单测通过 |
| **P2** | 批量体验与体积治理 | 拖入文件 / ⌘V 粘贴（先评估 wry 通道）· 剪枝（保存后静默）· 工程/导出体积提示 · 图片去重导出（默认关） | 撤销插入后保存 → `assets` 里无死条目；>10MB 有提示；A2 性能指标达标 |
| **P3** | 可选增强 | 源图裁剪（`clip-path` + 取景 UI）· AVIF/BMP 白名单 · 幻灯片级背景图 | 各自独立 PR，不通过不影响前一期 |

**回滚**：P0 是新增字段 + 新增 variant + 两处参数（`element_div` 加 `&Deck`），`git revert` 单步可退（老 deck 完全不受影响）；
P1/P2 只涉及 `main.rs` 与 `IDE_JS`，与 P0 解耦。

---

## 9. 验收（怎么算做完）

**Rust 单测（`cargo test`，新增约 8 条）**

1. `sniff_image` 5 种格式 + 「改名伪装」被拒 + 空文件被拒。
2. `image_size` 对 5 个固定夹具返回正确 `(w,h)`（假设 A4）。
3. `import_image` 同内容二次导入 → `reused = true`、`deck.assets` 条目数不变（去重）；>5MB 被拒。
4. `validate` 拒：`src` 悬空 `asset:0000000000000000` / 路径 / `http://` / 非白名单 mime 的 data URI / 超长 data URI / `fit` 非法 / `pos` 非法 / `assets` 键非法。
5. `add_image` 初始 frame：等比、不超画布 60%、居中、小图不放大。
6. `slide_html` 输出含 `data:image/png;base64,`、`--img-fit`、`draggable="false"`、`alt` 里的 `"` 被转义（`esc_attr`）。
7. `img_uri`：`asset:` 命中 / 未命中（→占位框）/ `data:` 原样。
8. `prune_assets`：删掉死条目、保留被引用的；`add_element type=image` 引用不存在的 hash 被拒并计入 `skipped`。
9. **上下文防泄**：造一个含 4MB `assets` 的 deck → `build_chat_context` 输出长度 < 20k 且不含 `base64,`。

**端到端（`bench/checks/check_image.py`，playwright）**

- 造 3 页 deck：PNG（带透明）、含 `<script>alert(1)</script>` 的 SVG、GIF（2 帧）。
- 断言导出 HTML 是单文件：`[...document.images].every(i => i.src.startsWith('data:'))`。
- 断言含脚本的 SVG **没有**触发 dialog（假设 A1）。
- 断言 `img.naturalWidth > 0` 且三张都渲染；`object-fit` 三态分别落到 `contain/cover/fill` 的计算样式。
- 编辑壳里：拖角柄后 `frame.w/h` 比例误差 ≤ 1%（等比锁生效）；按 Shift 拖角柄后比例明显改变。
- 像素一致性：预览 vs 导出（复用 `bench/checks/compare_pages.py` 口径）差异 0（假设 A3）。
- 性能：一页含 4MB 图，`apply()` 20 次 P95 < 150ms（假设 A2）。

**手工（编辑器）**：`⌘⇧I` → 选图 → 出现并可拖动 → 「替换…」→ 「适应画布」→ 撤销两次回到插入前。

---

## 10. 风险

| # | 风险 | 影响 | 缓解 |
| --- | --- | --- | --- |
| R1 | `deck.hppt.json` 变大（原图 ×1.33），git 仓库膨胀；undo 栈 clone 整个 `Deck` 会把大 base64 拷 20 份 | 内存 / 体验 | `assets` 值用 `Arc<str>`（clone 只加引用计数）· 单张 5MB + 单页 12MB + 64 条上限 · 保存/导出的体积提示 · P2 可选去重导出 |
| R2 | 大图导致每次落点重渲染变慢（整页 `innerHTML` 替换） | 体验 | 拖动期间不重渲染（已成立）；A2 实测兜底，退路是 `data-src` + JS 注入 |
| R3 | base64 泄进 AI 上下文 → 撑爆 160k 上限 | 功能不可用 | `build_chat_context` 不遍历 `assets` + `build_messages` 自检断言 + 单测 #9 |
| R4 | 概要重生丢图片元素 | 数据（可恢复） | 弹窗明示；`assets` 字节保留到下次保存剪枝前 |
| R5 | GIF 不受 reduced-motion 控制 | 无障碍瑕疵 | 文档记录为已知限制；不阻断 |
| R6 | `esc_attr` 漏改导致 `alt` 注入 | 安全 | 单测 #6 直接断言转义；实现清单把 `esc_attr` 单列 |
| R7 | 旧版二进制读新工程报 serde 错误 | 兼容 | 文档说明「图片元素需新版本」；`DECK_VERSION` 不升是已知取舍 |

---

## 11. 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-31 | 初版设计（模型 / 资产层 / 渲染 / 交互 / ops / 校验 / P0–P3 / 验收） |
| 2026-12-31 | **实现完毕**。与设计的差异（都是落地时的收敛，不是改需求）：① `img_uri` 之外多了 `miss_tail()`（占位框带 alt）与 `contains_long_base64()`（上下文防泄自检的判据：`base64,` 后 ≥200 个 base64 字符 —— 否则会把 schema 里那句 `base64,.+$` 误杀）；② `element_div` 多一个 `&mut budget` 参数做单页 12MB 预算；③ 导入层落在**新文件 `src/src/image.rs`**（不是 `model.rs`）；④ 读取宽高实做了 PNG/JPEG/GIF/WebP/SVG/**AVIF/BMP**（比计划的 5 种多两种，因为白名单里就有）；⑤ 「加元素」入口落在**活的下方面板**（原 `render_tab_doc` 里的两按钮是已下线死代码）；⑥ T2.1 只做了「拖入文件」（wry `with_drag_drop_handler` 直接给路径），「粘贴剪贴板图片」缺 GPUI 剪贴板位图 API；⑦ T3.1 裁剪做成数值输入（`style.clip-path: inset(...)`，没有拖拽取景浮层）；⑧ T3.2 去重导出**决定不做**；⑨ T3.4 背景图按计划不在本清单；⑩ A2 实测 P95 = 19.6–53ms（阈值 150ms） |
| 2026-12-31 | **按 Q1–Q4 拍板改写**：Q1 由「旁挂 `.assets/` 目录 + `render::Assets` 解析器 + 4 处签名改动」改为「`deck.assets` 顶层表 + `asset:<hash>` 引用」——§2 从磁盘资产层变成内存导入（`model::import_image` + `prune_assets`），§3.3 只需 `img_uri` 查表 + `element_div` 加 `&Deck` 参数，**三个 shell 入口与 5 个调用点签名不变**，§2.3（签名改动）整节删除；§5.1 新增「结构性剔除 base64」与上下文自检；§6 增加 `assets` 表校验与 12MB 单页预算；§9 增加单测 #9（上下文防泄）与 A2 性能断言；风险 R1/R3 改写 |
