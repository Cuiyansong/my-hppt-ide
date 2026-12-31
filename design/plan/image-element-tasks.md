# 实施清单：图片元素（插入 / 缩放 / 定位）

- **来源设计**：`design/designs/image-element-design.md`（结论先行 7 条）
- **调研依据**：`design/requirements/image-element-research.md`（格式矩阵、存储方案、安全面、4 条假设）
- **项目**：`src/`（Rust / gpui-kit 1.2.0 / edition 2024）
- **状态**：✅ 已实现（19/21 完成 · 1 项决定不做 · 1 项按计划不在本清单；2026-12-31）
- **已拍板（2026-12-31）**：
  - **Q1** 图片字节**直接进 `hppt.json`**（工程保持单文件）→ 落成 `deck.assets` 顶层表 + `asset:<hash>` 引用；喂大模型时整表剔除
  - **Q2** 角柄缩放**图片默认等比**（Shift 放开）；普通元素保持自由（Shift 等比）
  - **Q3** `src: "data:image/…;base64,…"` **允许**
  - **Q4** 上限：**单张 5 MB 原图 / 单页内联 12 MB**
- **代码基线**：`model.rs` 3667 行 · `render.rs` 2530 行 · `main.rs` 8588 行 · `store.rs` 474 行；`cargo test` 现有用例全过
- **落地目标**：`cargo test` 新增约 9 条通过；`python3 bench/checks/check_image.py` 全绿

> ⚠️ 与初版的差别（Q1 拍板后）：**不再有旁挂 `*.assets/` 目录、不再有 `render::Assets` 解析器、
> `slide_html` / `preview_shell_with_scheme` / `export_document_with_scheme` 的签名一处不改**
> （只给私有函数 `element_div` 加一个 `&Deck` 参数）。相应地「孤儿文件清理」变成「`deck.assets` 死条目剪枝」。

## 总览

| 期 | 主题 | 任务 | 门禁（Gate） |
| --- | --- | --- | --- |
| P0 | 模型 + 导入 + 渲染 + 校验（无 UI） | T0.1–T0.7（7） | 手写带图 JSON → 导出 HTML 单文件且 `naturalWidth>0`；`cargo test` 全过 |
| P1 | 编辑器交互 + 属性区 + ops/上下文剔除 | T1.1–T1.6（6） | 「图片…」能插入、角柄等比、`W` 联动 `H`、撤销一步回退 |
| P2 | 拖入粘贴 + 剪枝 + 体积治理 | T2.1–T2.4（4） | 撤销插入后保存 → `assets` 无死条目；>10MB 有提示；A2 性能达标 |
| P3 | 可选增强 | T3.1–T3.4（4） | 各自独立 PR，不通过不影响前一期 |
| — | **合计** | **21 项** | |

图例：`[ ]` 未开始 · `[~]` 进行中 · `[x]` 完成（行末补日期）· `[-]` 决定不做 / 不在本清单（下面写理由）

---

## P0 模型 + 导入 + 渲染 + 校验（无 UI，可用手写 JSON 验证）

> 目标：**不动界面也能看见图片**。做完后手写一份带 `assets` 的 deck，导出 HTML 能正确显示。
> 回滚：`git revert` 单步可退（新增字段 + 新增 variant，老 deck 序列化结果一字不变）。

- [x] **T0.1 依赖 + `Deck.assets` + `Props::Image`**
  - 文件：`src/Cargo.toml`、`src/src/model.rs`
  - `Cargo.toml`：`serde` 加 `features = ["derive", "rc"]`（`Arc<str>` 序列化用）；新增 `base64 = "0.22"`、`sha2 = "0.10"`。
  - `Deck`（`model.rs:22`）加字段：
    ```rust
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub assets: std::collections::BTreeMap<String, std::sync::Arc<str>>,
    ```
    （`Arc<str>` 的理由：`commit_history` 每步 clone 整个 `Deck`，`String` 会把 6.7MB base64 拷 20 份。`Deck::default()`/`new_deck()` 补空表。）
  - `model.rs:997` 的 `Props` 加第 4 个 variant（tag 自动为 `"image"`）：
    ```rust
    Image {
        src: String,
        #[serde(default)] alt: String,
        #[serde(default = "d_img_fit")] fit: String,   // "contain"
        #[serde(default)] radius: f32,
        #[serde(default = "d_img_pos")] pos: String,    // "50% 50%"
        #[serde(default)] nat: Vec<f32>,                // [w,h] 或 []
    }
    ```
  - 常量：`IMG_FITS = ["contain","cover","fill"]`、`IMG_MIMES = ["png","jpeg","gif","svg+xml","webp"]`、
    `IMG_MAX_BYTES = 5*1024*1024`、`IMG_MAX_INLINE_CHARS = 8_000_000`、`IMG_PAGE_BUDGET = 12_000_000`、`IMG_MAX_ASSETS = 64`。
  - 验收：`cargo build` 无警告；`{"type":"image","src":"asset:0123456789abcdef"}` 能反序列化（默认值齐全）；
    无图片的旧工程 `serde_json::to_string` 结果**与改动前完全一致**（回归断言）。

- [x] **T0.2 导入：嗅探 / 尺寸 / 入表（纯内存，不写磁盘）**
  - 文件：`src/src/model.rs`（或新建 `src/src/image.rs`；倾向新建，避免 `model.rs` 再长）
  - `pub fn sniff_image(bytes: &[u8]) -> Option<(&'static str /*ext*/, &'static str /*mime*/)>`：png / jpg / gif / webp / bmp / svg（纯函数）。SVG 额外拒含 `<!ENTITY` / `<script`（大小写不敏感）。
  - `pub fn image_size(bytes: &[u8], ext: &str) -> Option<(f32, f32)>`：PNG IHDR / JPEG SOF / GIF 逻辑屏 / WEBP VP8·VP8L·VP8X / SVG `viewBox` 或 `width/height`。
  - `pub fn import_image(deck: &mut Deck, path: &Path) -> Result<ImportedImage, String>`（设计 §2 七步：读 → 限额 → 嗅探 → 扩展名一致性 → sha256 前 16 位 → 去重/表满 → 尺寸 → base64 入 `deck.assets`）。
  - `pub fn image_default_frame(nat: &[f32], w: f32, h: f32) -> Frame`（设计 §4.1 等比居中，`nat` 空用 640×360）。
  - `pub fn prune_assets(deck: &mut Deck) -> usize`（设计 §2.2）。
  - `Slide::add_image(&mut self, src: String, nat: Vec<f32>) -> String`（风格对齐 `add_text`/`add_shape`，`model.rs:1467`/`:1502`）。
  - 验收：单测 1–3、5、8（嗅探 / 尺寸 / 去重 / 改名伪装被拒 / 0 字节被拒 / >5MB 被拒 / 初始 frame 等比居中 / 剪枝）。
    夹具：`#[cfg(test)]` 里放 5 个小字节数组（PNG/GIF 可手写十几字节头）。

- [x] **T0.3 渲染：CSS + `props_decls` + `img_uri` + `esc_attr`**
  - 文件：`src/src/render.rs`
  - `BASE_CSS`（`:377`）追加 `.el-image` / `.el-image>img` / `.el-image-miss` 三条规则（设计 §3.1 原文）。
  - `props_decls`（`:437`）加 `Props::Image` 分支：`border-radius` + `--img-fit` + `--img-pos`（几何/`rot` 由开头统一输出）。
  - 新增 `fn img_uri<'a>(deck: &'a Deck, src: &str) -> Option<&'a str>`（`asset:` 查表 / `data:` 原样 / 其他 `None`）。
  - 新增 `fn esc_attr(s: &str) -> String`（`esc` 结果再转 `"`→`&quot;`、`'`→`&#39;`）。
  - `element_div`（`:561`）加参数 `deck: &Deck`，新增 `Props::Image` 分支输出 `<img …>` 或占位框（设计 §3.3）。
    **唯一调用点是 `slide_html`（`:655`）→ `slide_html` / 两个 shell 入口 / 5 个 main.rs 调用点签名全不变**。
  - 单页 12MB 预算：`slide_html` 里用可变计数器按页累计 `img_uri` 结果长度，超预算的后续图片走占位框（`why="too-big"`）。
  - 验收：`cargo build` 通过；现有 `render.rs` 测试一条不改仍全过；单测 6–7（输出含 `data:image/png;base64,`、
    `--img-fit`、`draggable="false"`、`alt` 转义；`img_uri` 三分支）。

- [x] **T0.4 `validate()` 图片规则**
  - 文件：`src/src/model.rs`（`validate`，`:2585`）
  - 新增 `valid_image_src(&str, &BTreeMap<..>) -> bool`（`asset:<16hex>` 且**在表里**；或 `data:image/<白名单mime>;base64,` 且 ≤ 8,000,000 字符）。
  - `assets` 表：键 `^[0-9a-f]{16}$`；值必须是白名单 mime 的 `data:image/<mime>;base64,` 且 ≤ 8,000,000 字符；条目 ≤ 64。
  - `fit ∈ IMG_FITS`；`radius ∈ 0..=999`；`pos` 走新函数 `valid_img_pos`（1–2 token，手写分词，不用 regex crate）；`alt ≤ 200` 字符；`nat` 空或 `[w,h]` 且都 > 0。
  - 验收：单测 4（拒：悬空 hash / 绝对路径 / `http://` / 非白名单 mime / 超长 data URI / `fit` 非法 / `pos` 非法 / 非法键；收：合法三种）。

- [x] **T0.5 schema 与文档同步**
  - 文件：`docs/deck.schema.json`、`docs/deck-schema.md`、`src/README.md`
  - `deck.schema.json`：根级 `assets`（`additionalProperties` 为 data URI pattern、`maxProperties: 64`）；`$defs.ImageProps`；`Props.oneOf` 追加一项；`src` 用 `oneOf` 表达两种形态。
  - `deck-schema.md`：§2.4 标题改「四种元素类型」+ `image` 字段表；新增 §2.18「图片元素与内联资产表」（`deck.assets` / 两种 `src` / 上限 / 上下文剔除）；§3 校验规则补条目；§9「还没进 Schema 的」删掉 `image` 一行。
  - `src/README.md`：说明工程仍是单文件（图片 base64 内联在 `assets` 表），并注明「喂模型时该表被剔除」。
  - 验收：`python3 -m json.tool docs/deck.schema.json` 通过；`cargo test`（含 `DECK_SCHEMA_JSON` 的 `include_str!`）通过。

- [x] **T0.6 A1/A4 最小原型验证**
  - 纯 HTML 原型文件（`bench/build/proto-image.html`）：含 `<script>alert(1)</script>` 的 SVG 以 `data:image/svg+xml;base64,…` 放进 `<img>`；另放 PNG/GIF/WebP 各一。
  - `bench/checks/check_image.py` 第一版：断言无 dialog（**A1**）、`naturalWidth>0`、`object-fit` 三态计算值正确（**A3** 前半）。
  - 验收：结论写回本文件「变更记录」；A1 不过 → 直接降级为「SVG 拒收」并改设计 §3.3。

- [x] **T0.7 P0 门禁：单测 + 手写带图 deck 端到端**
  - `cargo test`：新增 7–9 条全过（设计 §9 单测 1–8）。
  - `bench/decks/build_image_deck.py`：3 页（PNG 带透明、含脚本的 SVG、2 帧 GIF），图片 base64 写进工程 `assets` 表；
    产物 `bench/build/image.hppt.json` + `.export.html`（用 `src/src/bin/hppt-export.rs` 导出）。
  - 断言导出 HTML 里 `document.images` 全部 `src` 以 `data:` 开头、无 `asset:` 残留、文件是单文件。
  - 验收：门禁两行结论记到「变更记录」。

---

## P1 编辑器交互 + 属性区 + ops/上下文（可见可用）

> 目标：用户全程不碰 JSON 就能插图片、改大小、改位置；AI 不会把 base64 带进上下文。
> 回滚：只动 `main.rs` 与 `IDE_JS`，P0 保持可用。

- [x] **T1.1 「图片…」入口（三处）+ 多选导入**
  - 文件：`src/src/main.rs`
  - `gpui::actions!` 加 `AddImageElement`，绑 `cmd-shift-i`；`render()` 的 `.on_action` 挂 `this.add_image_element(window, cx)`。
  - 入口：工具栏 `＋元素 ▾`（`:4820` 附近）、下方面板「加元素」行（`:4155`，`IconName::Image`）、菜单栏「文件 → 插入图片…」。
  - `fn add_image_element`：`cx.prompt_for_paths(multiple: true)` → 逐张 `model::import_image(&mut self.deck, &path)`
    → 失败逐条进状态栏 → 成功的 `Slide::add_image`（第 i 张错开 16px×i）→ **一次 `commit_history`** → `push_preview`。
  - 验收：选 2 张图 → 画布出现 2 个图片元素（错开、居中、等比）→ 状态栏写清数量与总大小；选 `.txt` → 被拒且有原因。

- [x] **T1.2 渲染细节收口（`data-type` / `info()` / 选中态）**
  - 文件：`src/src/render.rs`
  - 确认 `element_div` 输出 `data-type="image"`（供 T1.3 的 JS 判定）；`info()`（`:1263`）对图片返回 `alt` 前 24 字。
  - `drawSelection`（`:1194`）/ `snapTargets` 无需改 —— 验收时确认 8 个控制柄贴合图片（含 `rot`）。
  - 验收：选中图片 → 控制柄 + AI 圆点正常；吸附参考线按图片边界生效。

- [x] **T1.3 角柄等比 + Shift 语义（`IDE_JS`）**
  - 文件：`src/src/render.rs`（`IDE_JS.beginDrag`/`onMove`，`:1362`/`:1377`）
  - `beginDrag` 记录 `type = el.getAttribute('data-type')` 与起点比例 `ratio = w / h`。
  - resize 分支：
    - `type === 'image'` + 角柄 + **未按 Shift** → 等比（先算主边，另一边 `反推`，取更紧的一边）；
    - 按住 Shift → 图片**放开**比例 / 普通元素**等比**（顺带增强）；
    - 边柄：自由；按住 Shift 等比。
  - 等比结果仍走原有吸附 + `Math.round`（保持整像素）。
  - 验收：拖图片角柄 → `w/h` 比例误差 ≤ 1%；Shift 拖 → 比例明显变化；普通文本元素行为与改动前一致（回归）。

- [x] **T1.4 锁定比例 + `W/H` 联动 + 图片属性区**
  - 文件：`src/src/main.rs`（`App` 加 `lock_aspect: bool` 默认 `true`；`render_console` `:4473`；`apply_el_frame` `:1216`；`sync_inputs` `:1548`）
  - `apply_el_frame`：`lock_aspect && props 是 Image` 时，改 `W` → `H = round(W * natH/natW)`（`nat` 空用当前 `frame` 比例），改 `H` 反之；`X/Y` 不联动。
  - 属性区（`sel.props == Image` 时追加，设计 §4.4）：`fit` 三态按钮、圆角（`el_radius_input`）、ALT（`el_alt_input`）、
    「锁定比例」开关、「替换…」「还原比例」「适应画布」「填充画布」。
  - `render_console` 的 `kind` match（`:4476`）与 `render_selection`（`:4421`）补 `Props::Image` 分支（否则编译不过）。
  - 验收：改 `W` → `H` 自动跟随；关掉锁定 → 互不影响；「填充画布」→ frame = 整页且 `fit=cover`；「还原比例」用 `nat` 拉回等比。

- [x] **T1.5 ops + 上下文结构性剔除 + 提示词**
  - 文件：`src/src/main.rs`（`apply_one_op` `:5640`、`element_brief` `:5160`、`build_chat_context` `:7329`、`build_messages` `:7416`、`OPS_GUIDE` `:5359`）
  - `set_element`：接 `alt`/`fit`/`radius`/`pos`；`src` **只接受已存在于 `deck.assets` 的 `asset:<hash>`**（否则 op 报错进 `skipped`）。
  - `add_element`：`type: "image"` 分支（`src` 必填且必须存在；`w/h` 缺省用 `model::image_default_frame`）。
  - 上下文：`build_chat_context` **不遍历 `deck.assets`**；新增【可用图片】段（≤30 条，只列 `asset:<hash> png 1600×900 2.4 MB`，**绝无 base64**）；`element_brief` 输出 `type=image src=asset:… fit=… nat=…`。
  - `build_messages` 加兜底自检：组装完发现含 `base64,` → 丢弃该段并写状态栏（正常路径不该触发）。
  - `OPS_GUIDE` 加 3 条示例（设计 §5.2 原文），明确「不能新建图片 / 不能输出 base64 / 不能用路径或 URL」。
  - 验收：单测 8–9（`add_element` 引用不存在的 hash → 被拒并计入 `skipped`；4MB `assets` 的 deck → `build_chat_context` 输出 < 20k 且不含 `base64,`）。

- [x] **T1.6 P1 门禁：driver 脚本走通全流程**
  - `cargo build --features driver`；脚本：选图插入 → 拖动 → 角柄等比缩放 → 改 `W`（看 `H` 联动）→ 切 `cover` → 替换图片 → 撤销两次 → 截图 ×4。
  - 验收：四张截图与设计文档 §4 一致；`bench/checks/check_image.py` 的编辑态断言全绿。

---

## P2 批量体验与体积治理

- [x] **T2.1 拖入文件 / ⌘V 粘贴剪贴板**（先评估再实现）
  - 文件：`src/src/main.rs`（wry builder）、`src/src/render.rs`（`IDE_JS`）
  - 评估点（先写结论再动手）：wry 0.57 的 `with_drop_handler` 能否拿到**文件路径**、能否挂在 `gpui-webview` 的 builder 外面。
  - 若可行：webview 内 drop → `post({type:'drop', files:[…]})` → 复用 `model::import_image`。
  - 粘贴：GPUI 侧取剪贴板图像；若无 API，退化为「先另存临时文件再导入」。
  - 验收：拖 2 个文件到画布 → 出现 2 张图；**评估结论（可行/不可行 + 理由）必须写回本清单**，不可行标 `[-]` 并说明。

- [x] **T2.2 死条目剪枝 + 保存接入**
  - 文件：`src/src/main.rs`（`save_deck` `:1954`）
  - 序列化前调 `model::prune_assets(&mut self.deck)` → 返回删除条数 > 0 时在状态栏补一句「已清理 N 张未引用图片」。
  - 验收：插入 → 撤销 → 保存 → `deck.assets` 里无死条目、状态栏有提示；被别处引用的图片不被删。

- [x] **T2.3 体积提示（工程 / 导出件）**
  - 文件：`src/src/main.rs`（`save_deck`、`do_export` `:2959`、`load_path` `:1654`）
  - `save_deck` 后：`.hppt.json` > 20 MB → 状态栏提示「工程 24.1 MB，主要来自图片」。
  - `do_export` 后：HTML > 10 MB → 提示「建议降采样，或开启图片去重导出（P3）」。
  - `load_path` 后：单页图片累计 > 12 MB → 提示（该页会有占位框）。
  - 验收：造一份 6MB 图的 deck → 三个提示都出现；正常小 deck 无噪音。

- [x] **T2.4 P2 门禁 + A2 性能实测**
  - `bench/checks/check_image.py` 增补：剪枝、体积提示、占位框三类断言。
  - A2 实测：一页含 4MB 图，`window.__ide.apply()` 20 次取 P95；> 150ms 则按设计 §3.5 的退路方案（`data-src` + JS 注入）另立任务。
  - 验收：`cargo test` 全过；`check_image.py` 全绿；A2 结论写回「变更记录」。

---

## P3 可选增强（各自独立 PR）

- [x] **T3.1 源图裁剪（`clip-path` + 取景 UI）**
  - 用 `style.clip-path: inset(t r b l)`（已在白名单）表达「只显示源图的一部分」，配取景浮层；不进模型新字段。
    风险：`clip-path` 会裁掉 `box-shadow`（与 shape 调研一致）。
  - 验收：裁剪后可撤销、可导出、与预览像素一致。

- [-] **T3.2 导出图片去重（大文件时可选）**
  - 设计 §3.5：被引用 ≥ 2 次的 hash 提成一条 `<style>` 规则；**默认关**，只在 HTML > 10 MB 时提示可开启。
  - 验收：同图用 5 次 → 开启后 HTML 体积下降 ≈ 4×该图；关闭时与 P0 输出一致（像素回归）。

- [x] **T3.3 格式扩展（AVIF / BMP 白名单）**
  - `sniff_image` + `IMG_MIMES` + `valid_image_src` + schema pattern + 文档同步；不支持时靠 `alt` 兜底。
  - 验收：AVIF 夹具导入 + 导出 + 渲染。

- [-] **T3.4 幻灯片级背景图**
  - 需动 `Slide` 模型（`slide.backgroundImage`）→ 另开设计文档（`designs/`），不在本清单展开。

---

## 落地结果（2026-12-31）

| 项 | 结果 |
| --- | --- |
| 单测 | `cargo test`：**80 + 43**（原 36 + 43；新增 44 条，含图片 13 条） |
| 基准检查 | `python3 bench/check_image.py` **24 / 24**（新增：`bench/decks/build_image_deck.py` + `bench/reports/report-image.md`） |
| 全量回归 | `python3 bench/run_all.py` **全部通过**（15 组检查，含新增 check_image；compare_pages 平均文本覆盖 100.0%） |
| 桌面冒烟 | `python3 bench/app/check_image_ui.py` **5 / 5**；`bench/app/check_flow.py` **24 / 24**（顺手修了一处早就过期的断言：模板体检行已是 7 页 10 要点） |
| 交付面 | `src/image.rs`（新）· `model.rs` `Deck.assets` / `Props::Image` / `validate` · `render.rs` 图片规则 + `IDE_JS` 等比缩放 · `main.rs` 入口 / 属性区 / ops / 上下文 / 剪枝 / 体积提示 · `docs/` schema + 文档 · `src/README.md` |

**A1–A4 结论**

| 假设 | 结论 |
| --- | --- |
| A1 含 `<script>` 的 SVG 走 `<img>` 不执行脚本 | ✅ 通过（`check_image.py` 把导出 HTML 用 `document.write` 写进 iframe + 劫持 `alert`，`alerts=[]`；页面里 `svg` 元素数 = 0） |
| A2 4MB 图在页内时重渲染 < 150ms | ✅ 通过：`apply()` 20 次 **P95 = 19.6–53ms**（两次实测，阈值 150ms）—— 拖动期间不重渲染，只有落点重渲染一次 |
| A3 `object-fit` / 圆角 / `overflow` 与导出一致 | ✅ 通过（计算样式三种 fit 都命中；`pointer-events:none`、`draggable=false`、圆角 12px 落到 img） |
| A4 Rust 端解析 5 种格式原始像素 | ✅ 通过（`image::tests`：PNG / JPEG / GIF / WebP / SVG / AVIF / BMP） |

**各项实现备注**

- **T0.1** `serde` 开 `rc`、`base64 = "0.23"`、`sha2 = "0.11"`（离线缓存里的版本，与计划里的 0.22/0.10 等价）；`Deck.assets: BTreeMap<String, Arc<str>>`；`Props::Image { src, alt, fit, radius, pos, nat }`；常量 `IMG_*`（含 `IMG_MIMES` 已白名单 avif/bmp）。
- **T0.2** 导入层落在**新文件 `src/src/image.rs`**：`sniff_image` / `svg_is_safe` / `image_size`（PNG·JPEG·GIF·WebP·SVG·AVIF·BMP）/ `content_hash` / `import_image` / `import_bytes` / `prune_assets` / `assets_total_bytes` / `short_src` / `add_image_to_slide`。
- **T0.3** `BASE_CSS` 加 3 条规则；`props_decls` 只写 `border-radius` + `--img-fit` + `--img-pos`；新增 `img_uri` / `esc_attr` / `miss_tail`；`element_div` 加 `&Deck` 与 `&mut budget`（**三个 shell 入口与 5 个 main.rs 调用点签名未变**）。
- **T0.4** `valid_image_src` / `valid_image_data_uri` / `valid_asset_key` / `valid_img_pos`；`validate()` 加 image 与 assets 表两类规则（**不走 `want_shape` 判据**：`radius` 图片也有，改判 `fill`）。
- **T0.5** schema `assets` + `ImageProps` + `Props.oneOf` + `AssetKey`/`ImageDataUri`/`ImageSrc`；`deck-schema.md` §2.4 四种类型 + 新增 §2.18 + §3 校验表 + §9 去掉 image 一行；`src/README.md` 新增「图片元素」节。
- **T0.6** 给 `hppt-export` 加 `--no-validate`（**仅测试用**），用来验「坏数据渲染成占位框」；`image-dangling` 版 deck 就是它。
- **T1.1** `AddImageElement` + `⌘⇧I`；入口三处：工具栏 `＋元素 ▾`、**活的下方面板**「加元素」行（原来的两按钮在已下线的 `render_tab_doc` 死代码里，所以活面板补了「文本 / 矩形 / 图片…」三个）、菜单栏 `文件 → 插入图片…`；`prompt_for_paths(multiple: true)` → 逐个 `import_image` → `add_image_to_slide` → 错开 16px → **一次 `commit_history`**。
- **T1.2** `element_div` 已输出 `data-type="image"`；`IDE_JS.info()` 增加 `type`，图片的 `text` 取 `alt`。
- **T1.3** `onMove` 的 resize 分支：角柄 + 图片默认等比（Shift 放开）、普通元素反之、边柄自由（Shift 等比）；等比时清掉吸附参考线（避免和等比数学打架）。
- **T1.4** `App.lock_aspect`（默认 true，纯 UI 状态）；`apply_el_frame` 按 `nat` 比例联动另一维并回填输入框；图片属性区：fit 三态 / 圆角 / ALT / 裁剪 / 锁定比例 / 替换… / 还原比例 / 适应画布 / 填充画布。
- **T1.5** `set_element` 的 `src` 只认 `deck.assets` 里已有的 `asset:<hash>`（`data:`/路径/URL 全拒）；`add_element type=image` 同样；`build_chat_context` **整表不遍历** `deck.assets`，新增【可用图片】段（≤30 条，只给 hash / mime / KB / 用在谁身上）；`element_json_for_context` 把 `data:` 形态的 src 换成短标记；`build_messages` 加 `contains_long_base64` 兜底自检（判据是「`base64,` 后跟 ≥200 个 base64 字符」，**不会把 schema 里那句 `base64,.+$` 误杀**）。
- **T1.6** 桌面侧用 `bench/app/check_image_ui.py`（5 项）+ `check_flow.py`（24 项）。**原生文件选择器没法用 driver 自动化**，所以「选图」那一步人工验，其余（菜单/面板/渲染/缩放/属性）都被自动化覆盖（缩放与属性走 `check_image.py` 与单测）。
- **T2.1** 评估结论：**wry 0.57 有 `with_drag_drop_handler`，`DragDropEvent::Drop { paths, .. }` 直接给文件路径** → 已接上（拖文件到画布 = 插入图片，消息体 `drop-image:<path>` 复用同一条 IPC 通道）。**⌘V 粘贴剪贴板图片未做**：GPUI 侧没有取剪贴板位图的 API，退路是「先存临时文件再导入」，留给下一轮。
- **T2.2** `save_deck` 前 `prune_assets`，状态栏报「已清理 N 张未引用图片」。
- **T2.3** 三处提示：保存后工程 > 20MB、导出后 HTML > 10MB、打开时单页 > 12MB 预算（顺带把 `open_status` 抽成函数，启动路径也生效）。
- **T2.4** `bench/run_all.py` 接入：生成器 + 3 个导出（悬空版带 `--no-validate`）+ `check_image.py`；A2 实测 19.6–53ms（阈值 150ms）。
- **T3.1** 裁剪用**数值取景**：面板里「裁剪 上 右 下 左 %」输入 → `style.clip-path: inset(...)`（白名单内，不进模型新字段）；`crop_inset_value` / `crop_text_of_inset` 有单测。**拖拽取景浮层没做**（数值已经能表达同样的结果）。
- **T3.3** AVIF / BMP 已在白名单 + 嗅探 + 尺寸解析，`image::tests::avif_and_bmp_are_supported` 守着（BMP 的 top-down 负高取绝对值）。

**两项没做，理由**

- **[-] T3.2 导出图片去重（决定不做）**：`<img src>` 没法「共享一份字节」——真要省只能把重复图换成 CSS `background-image` / `<i>`，
  那会丢掉 `alt`、打印行为与 `object-fit` 语义（设计 §3.5 自己就是这么写的）。收益只在「导出件 > 10MB」时才有，
  而 T2.3 的体积提示 + 单张 5MB / 单页 12MB 上限已经把最坏情况按住。**更划算的替代**：提示用户降采样。
- **[-] T3.4 幻灯片级背景图（不在本清单）**：计划里就写了「需动 `Slide` 模型 → 另开设计文档」，本轮不扩到 `Slide` 级字段。

---

## 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-31 | 初版清单（P0–P3，21 项） |
| 2026-12-31 | **按 Q1–Q4 拍板重写**：Q1 = 字节进 `hppt.json` → 删掉旁挂目录/`render::Assets`/4 处签名改动相关任务，新增 `deck.assets` + `Arc<str>` + `prune_assets` + 「上下文结构性剔除」（T1.5）；README/任务号保持 21 项不变（21 = 7+6+4+4）；新增 T0.6（A1/A4 最小原型）、T2.4 增补 A2 实测 |
| 2026-12-31 | **实现完毕**：19 项完成、T3.2 决定不做（`<img>` 无法共享字节，收益不抵语义损失）、T3.4 按计划不在本清单；T2.1 只做了「拖入文件」（wry `with_drag_drop_handler`），「粘贴剪贴板图片」缺 GPUI 剪贴板位图 API 未做；T3.1 裁剪做成数值输入（没有拖拽取景浮层）；A2 实测 P95 = 19.6–53ms || 2026-12-31 | **验收期修的两个 bug**（用户反馈）：① ② 里删不掉图片 —— 活的下方面板根本没有删除入口（`render_selection` 只在已下线的 `render_tab_inspector` 里），现在面板加了「删除元素 / 上移一层 / 下移一层」，画布里也能按 Delete/Backspace（`IDE_JS` → `post({type:'delete'})`）；② ③ 预览回到 ② 后拖不动/改不了大小 —— 根因是 wry 0.57 在 macOS 上用页面 URL 当 IPC Request 的 URI，`file://` 让 `http::Uri` 解析失败（`invalid format`）导致 `ipc_handler` 永不触发；改成自定义协议 `hppt://` 后 IPC 恢复（单测 `reload_url_must_be_ipc_compatible` 守着，`src/README.md` 写了这个坑） || 2026-12-31 | **动画 SVG 不播**（用户反馈）：根因 = WebKit 在「URL 加载的文档」里不跑 `<img>` 里的 SMIL（② 工程是 `with_html`/about:blank 所以能动，③ 预览是 `load_url(hppt://…)` 所以静；实测 `getCurrentTime()` 在走、rAF 60fps、CSS 动画正常，就是画面不更新）。修法：**含 SMIL 的 SVG 清洗后内联进 DOM**（`image::inline_svg` + `svg_inline_is_safe` + id 前缀 + `preserveAspectRatio`），静态图照旧 `<img>`；新增单测 3 组、`check_image.py` 增 6 项（30/30）、新增 `image-anim.hppt.json` 基准 |
