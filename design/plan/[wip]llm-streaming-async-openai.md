# 实施清单：[WIP] 大模型调用换成 async-openai + 流式「思考过程」+ reasoning_effort 开关

- **类型**：实施清单（WBS）
- **状态**：🚧 WIP（仅规划，未开工）
- **范围**：`src/`（Rust 2024 / gpui-kit 1.2.0）、`src/.hppt-ide/config.json`、`docs/`、`src/README.md`
- **代码基线**（规划时实测）
  - `src/src/main.rs` → `call_model` **7443**（现在用 `std::process::Command::new("curl")` 发非流式 POST）、`build_messages` **7416**、
    `send_chat` **3617**、`send_chat_text` **3633**、`render_chat`（聊天面板，含气泡/「可以试试」推荐 tag）、
    `ai_config_dialog` **3261**、`ai_profile_apply` **3211**、`CHAT_CONTEXT_MAX_CHARS` **5114**
  - `src/src/store.rs` → `AiConfig` **91**（6 个字段）、`AiStore { profiles, active }`（多档案）、`load_store`/`save_store`
  - 依赖：`Cargo.lock` 里已有 `reqwest 0.12.28` / `tokio 1.55.1` / `hyper 1.13.1`（gpui 栈带来的），**没有** `async-openai`
  - 测试基线：`cargo test` 62（app）+ 33（export）通过；`python3 bench/run_all.py` 13 项全绿
- **前置结论**（沿用既有决策，不再讨论）
  1. 配置是**多档案**结构（`profiles[]` + `active`），每个档案一份 `AiConfig`；生效那份由 `AiStore::active()` 取。
  2. 主题约束（`theme_chat_context`）在 system 消息里、排在提示词之前，优先级高于用户消息 —— 换 SDK 不动这个口径。
  3. API Key 只走 `Authorization` 头，**界面/日志/错误文本永不回显**。

## 0. 结论先行（这次要做什么）

| 要做的 | 不做的 |
| --- | --- |
| 把 `call_model` 的 `curl` 子进程换成 `async-openai`（官方 OpenAPI 的 Rust 客户端） | 不改 `build_messages` / 上下文拼装 / `apply_reply_ops` 的协议 |
| 用一个**专用 tokio runtime**（独立线程，`OnceLock<Runtime>`）包住所有 HTTP 调用 | 不让 gpui 的主执行器变成 tokio（gpui 是 smol 系） |
| 支持**流式**返回：把 `reasoning_content`（思考）与 `content`（正文）分开流式落到聊天气泡 | 不做「思考过程」的落盘 / 存历史（只在本轮内存里显示） |
| 配置里加 `reasoning_effort`（下拉：默认 / low / medium / high）+ `extra_body`（JSON，原样合并进请求体） | 不为各家供应商做适配层（`thinking:{type:…}` 这类异构参数走 `extra_body`） |
| 请求可取消（`chat_busy` 期间再点 = 取消 / 或按新口径） | 不动 `chat_busy` 的「上一条没回来不许再发」既有语义（见 T2.4 讨论点） |

> 一句话：**协议层交给 crate，传输层交给专用 tokio runtime，UI 层只多一个「思考中/可展开的思考」区块和一个 `reasoning_effort` 下拉。**

## 1. 为什么选 async-openai（决策记录）

| 候选 | 结论 | 理由 |
| --- | --- | --- |
| **`async-openai`** | ✅ 采用 | 官方 OpenAPI 生成、覆盖 chat/tools/streaming；`ChatCompletionRequest` 里有 `reasoning_effort`、`extra_body`；`Client::with_config(OpenAIConfig::new().with_api_base(...))` 支持 OpenAI 兼容端点（本项目 `base_url` 就是兼容端点） |
| `genai` | ⏸ 备选 | 多供应商统一很好，但本项目只用 OpenAI 兼容协议；换它收益是「以后接 Anthropic/Gemini」，代价是类型层自己要重新包一层 |
| `ureq` / `reqwest(blocking)` 手写 | ⏸ 备选 | 只做非流式的话最轻（~40 行）；但想要**流式**就得自己解 SSE 帧，`async-openai` 已经给了 `ChatCompletionResponseStream` |
| 继续 `curl` | ❌ 不采用 | 流式要自己拆 `curl` 的 stdout SSE 帧，不可测、不可取消 |

### 1.1 运行时模型（关键）

```
gpui 主线程（smol 执行器）
  └─ cx.spawn(...)              ← 只做 UI：收事件、刷新气泡、写 chat_msgs
gpui 后台线程（cx.background_spawn）
  └─ async move { ... }         ← 桥接：拿专用 runtime 的 handle
       tokio::runtime::Runtime   ← OnceLock 单例（多线程 runtime，worker 2~4）
         └─ async_openai::Client::chat().create_stream(request)   ← 真正发 HTTP / 解 SSE
```

- `fn ai_runtime() -> &'static tokio::runtime::Runtime`（`std::sync::OnceLock`，首次调用时 `Builder::new_multi_thread().worker_threads(2).enable_all().build()`）。
- 所有 `async-openai` 调用都在 `ai_runtime().spawn(...)` 或 `ai_runtime().block_on(...)` 里跑；
  **绝不**在 gpui 的 future 上直接 `.await` tokio 专属 IO。
- 单测不碰真网络：把「发请求」抽成 `trait ChatClient { fn stream(&self, req) -> impl Stream }`，
  单测用假 client（回放固定 SSE 帧）验证：流式增量拼接、`reasoning_content` 与 `content` 分流、错误文本、取消。

## 2. 数据模型改动（`src/src/store.rs`）

```rust
pub struct AiConfig {
    // …既有 6 项（base_url / api_key / model / system_prompt / outline_prompt / deck_prompt）
    /// 思考强度："" = 不传（用服务端默认）| "low" | "medium" | "high"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reasoning_effort: String,
    /// 额外请求参数：**原样**合并进 /chat/completions 请求体（顶层键）
    /// 例：{ "thinking": {"type":"enabled"}, "temperature": 0.3, "max_tokens": 8192 }
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub extra_body: std::collections::BTreeMap<String, serde_json::Value>,
    /// 流式输出（默认 true：要显示思考过程就必须流式）
    #[serde(default = "d_true")]
    pub stream: bool,
}
```

- **保留键保护**：`extra_body` 里出现 `model` / `messages` / `stream` 时**忽略并告警**（`extra_body` 不允许覆盖这三项）。
- 旧 `config.json` 兼容：三个新字段都 `#[serde(default)]`，缺字段 = 默认值（`reasoning_effort` 空、`extra_body` 空、`stream` 默认 `true`）。
- 多档案：`reasoning_effort` / `extra_body` / `stream` 是**每档案独立**的（换模型往往要换思考强度）。

## 3. 分阶段任务

### P0 换引擎（行为等价，先不流式）

> 目标：把 `curl` 换成 `async-openai`，其它行为一模一样（非流式、同一段 system 上下文、同一份错误文案）。
> 回滚：`git revert` 单步；`Cargo.toml` 加的回滚即删。**验收：`cargo test` 与现状逐条一致。**

- [ ] **T0.1 引依赖 + 运行时单例**
  - `src/Cargo.toml`：`async-openai = "0.28"`（版本以 crates.io 当时最新为准）、`tokio = { version = "1", features = ["rt-multi-thread","macros","time"] }`、`futures-util = "0.3"`。
  - `src/src/main.rs` 新增 `fn ai_runtime() -> &'static tokio::runtime::Runtime`（`OnceLock` + `new_multi_thread().worker_threads(2).enable_all()`）。
  - 验收：`cargo build` 无 warning；`cargo test` 仍 62 + 33。
- [ ] **T0.2 抽出「发请求」边界**
  - 新增 `enum ChatEvent { Thinking(String), Content(String), Done { finish: Option<String> }, Err(String) }`。
  - `fn call_model_stream(cfg: &store::AiConfig, context: Option<&str>, history: &[(String,String)]) -> impl Stream<Item = ChatEvent>`（真实实现走 `async-openai`）。
  - 旧的 `fn call_model(...) -> Result<String, String>` 保留为薄封装（消费上面的流、把 `Content` 拼起来），**先不改任何调用点**。
  - 错误文案保持现状口径（"接口地址为空（配置 → 大模型配置…）" 等），且**不带 API Key**。
  - 验收：`cargo test` 全过；用真端点手测一次概要改写、一次工程 ops 改稿都能成。
- [ ] **T0.3 单测：假 client 回放**
  - `trait ChatClient`：`fn stream(&self, req: ChatRequest) -> Pin<Box<dyn Stream<Item = ChatEvent> + Send>>`。
  - 假 client 回放 3 段增量（含 `reasoning_content` 与 `content`），断言：正文拼接正确、思考与正文分流、`Done` 只发一次、错误文本可读。
  - 验收：新增 ≥4 条单测；`cargo test` 全过。
- [ ] **T0.4 `reasoning_effort` / `extra_body` / `stream` 进 `AiConfig`**
  - 请求组装：`ChatCompletionRequestArgs::default().model(..).messages(..)` → 若 `reasoning_effort` 非空则 `.reasoning_effort(..)`；再把 `extra_body` 的键值逐个塞进 `extra_body`（crate 的 `extra_body: HashMap<String, Value>`）。
  - 单测：`extra_body` 合并、`model/messages/stream` 键被拒、旧 JSON 缺字段仍能读。
  - 验收：`cargo test` 新增 ≥3 条通过。

**Gate P0**：`cargo test` 全绿 + 真端点双阶段各跑通一次 + `bench/run_all.py` 13 项全绿（bench 不碰模型，作为「没改坏」的基线）。

### P1 流式 + 「思考过程」显示

- [ ] **T1.1 `ChatMsg` 增加思考段**
  - `struct ChatMsg { role: ChatRole, text: String, thinking: String }`（`thinking` 默认空）。
  - 概要（`outline_msgs`）与工程（`chat_msgs`）两个列表都用同一结构；`history` 组装时**只发 `text`**（思考不回灌模型，避免自我污染）。
  - 验收：现有单测中对 `ChatMsg` 的断言改为字段结构；`history` 单测确认 `thinking` 不在 payload 里。
- [ ] **T1.2 `send_chat_text` 改成消费流**
  - 发完用户消息先 push 一条 `ChatRole::Assistant` 的空壳消息（`text=""`, `thinking=""`），边流边更新：
    `Thinking(delta)` → 追加到 `thinking`；`Content(delta)` → 追加到 `text`；`Done/Err` → 收尾。
  - 每次增量 `this.update_in(cx, ...)` + `cx.notify()`；节流：**每 ≥80ms 或 ≥200 字**刷新一次（否则每 token 一次 render 会卡）。
  - 保留「AI 正在思考…」占位与 `chat_busy` 语义；`chat_reply_note` 收尾文案照旧。
  - 验收：真端点长回答时消息逐字长出来（不是等 10 秒一次性出现）；`cargo test` 全过。
- [ ] **T1.3 渲染：思考折叠块**
  - `render_chat` 的气泡里：`thinking` 非空时，气泡上方加一个可折叠小条（`▸ 思考过程 · N 字` / `▾ 收起`），展开看灰字（`muted_foreground`、`text_xs`、`SelectableText`，`max_h(160)` 内部滚动，跟长回复同样处理）。
  - 仅 `ChatRole::Assistant` 且 `thinking` 非空时出现；思考中显示 `思考中…` 动效文案（纯文字，不加动画）。
  - 验收：截图确认折叠/展开切换正常；空 `thinking`（`stream=false` 或模型不回 `reasoning_content`）时界面与现在完全一致。
- [ ] **T1.4 工程阶段 ops 解析仍只认 `text`**
  - `apply_reply_ops` 输入不变（`text` 字段），思考段永不参与 ops 提取；`extract_ops_block` 加一条测试：ops 代码块出现在 `thinking` 里时**不应用**。
  - 验收：新增单测 1 条通过。

**Gate P1**：真端点下（1）思考与正文分开展示、（2）正文增量出现、（3）ops 只从正文提取、（4）`cargo test` 全绿。

### P2 配置项 + 弹窗

- [ ] **T2.1 弹窗加 `reasoning_effort` 下拉**
  - `ai_config_dialog` 内、模型输入框下方一行：`思考强度` + 四个按钮/下拉：`默认(不传)` / `low` / `medium` / `high`（当前档案的值高亮）。
  - 取值写入 `ai_store.active_mut().reasoning_effort`，随「保存」落盘（或点击即写，与 `ai_profile_apply` 一致 —— 建议点击即写，减少「忘了保存」）。
  - 验收：切档案后该行跟着变；落盘 JSON 能看到字段。
- [ ] **T2.2 弹窗加「额外参数（JSON）」输入框**
  - 多行/单行输入 + 校验：必须能解析成 **JSON 对象**；`model`/`messages`/`stream` 键**不接受**（提示原因）；其它键原样保留（含嵌套对象/数字/布尔）。
  - 输入非法时输入框下方红字提示，点「保存」不落盘。
  - 验收：单测覆盖 4 种输入（合法对象 / 非对象 / 保留键 / 非法 JSON）；界面提示可见。
- [ ] **T2.3 `stream` 开关**
  - 默认 `true`。弹窗里一个「流式输出（显示思考过程需要）」复选/开关；关掉时走非流式路径（`call_model` 老逻辑，`thinking` 空）。
  - 验收：关掉后行为与现状一致（等整段返回）。
- [ ] **T2.4 「正在回复时再点」的口径**（⚠️ 待确认，见 §5 Q1）
  - 方案 A（保守，现状）：`chat_busy` 期间不发第二条，状态栏提示「上一条还在回复中」。
  - 方案 B（新增取消）：`chat_busy` 期间把「发送」换成「取消」，点它 abort 当前流（drop stream + `chat_busy=false`）。
  - 默认按方案 A 实现，B 留作后续。
  - 验收：`chat_busy` 期间连点不会并发两次请求（有单测/手测证据）。

**Gate P2**：三种参数都能在弹窗里改并落盘；关流式/开流式两种路径都通；`cargo test` 全绿。

### P3 文档 + 回归

- [ ] **T3.1 `src/README.md`**：AI Chat 段补「引擎：async-openai + 专用 tokio runtime（`ai_runtime()`）」、`reasoning_effort` / `extra_body` / `stream` 三个字段、思考折叠块、取消口径；配置结构示例更新。
- [ ] **T3.2 `docs/`**：若 `deck-schema.md` 有提到「大模型调用」的段落（搜 `curl` / `call_model`），改成新口径；`design/plan/README.md` 索引状态从 🚧 改 ✅ 并补日期。
- [ ] **T3.3 回归**：`cargo test`（新增单测计入基线）+ `python3 bench/run_all.py`（13 项，与 LLM 无关但防误伤）+ 真端点手测清单（见 §4）。
- [ ] **T3.4 清理**：删掉旧 `call_model` 里 `curl` 相关代码与 `std::process::Command` 用法（若其它地方没有用到 `Command`，`Cargo.toml` 不必加 `process` 相关 feature；确认无残留 `--max-time 180` 常量）。

**Gate P3**：文档与实际一致；`grep -n "curl" src/src/*.rs` 为 0。

## 4. 手测清单（真端点，每期结束至少跑一次）

| # | 场景 | 期望 |
| --- | --- | --- |
| 1 | ① 概要发「优化和润色」 | 思考（若模型给）与 Markdown 代码块分开展示；正文增量出现；编辑器被整篇替换 |
| 2 | ② 工程发「整体美化排版」 | 同上；ops 代码块从正文提取（不在思考里）；预览已刷新 |
| 3 | `reasoning_effort=high` vs `默认` | 服务端行为差异（思考更长 / 或接受该参数不报错） |
| 4 | `extra_body={"thinking":{"type":"enabled"}}` | 请求被接受，思考段出现 |
| 5 | `stream=false` | 等整段返回，界面与现状一致，没有思考折叠块 |
| 6 | 错误端点 / 错 Key | 错误原文可读、**不含 API Key**、`chat_busy` 能恢复 |
| 7 | 长回答（>3000 字） | 气泡内滚动正常；流式期间 UI 不卡（无每 token 重排） |
| 8 | 切档案（多配置） | 各自 `reasoning_effort` / `extra_body` 独立生效 |

## 5. 待确认问题（开工前答掉）

- **Q1**：`chat_busy` 期间点「发送」/ 推荐 tag → **A** 继续拦住（现状）还是 **B** 变成「取消当前请求」？（默认 A，B 作为后续）
- **Q2**：思考过程要不要**存进 deck / 历史**？建议：不存，`history` 只发 `text`（防止自我污染 + 省 token）。
- **Q3**：`extra_body` 是**每档案**独立（建议）还是全局一份？
- **Q4**：是否要顺带支持 streaming 的**中途停止保留已收到的部分**（取消后是否保留半截正文）？建议：保留已收到部分并标「已取消」。

## 6. 风险与对策

| 风险 | 对策 |
| --- | --- |
| 在 gpui future 里直接 `.await` tokio-only IO → 运行时报「no reactor running」 | 强制所有 HTTP 走 `ai_runtime()`；`ChatClient` trait 边界里只有 tokio 代码 |
| 每 token 刷新导致 UI 卡顿 | T1.2 的节流（≥80ms / ≥200 字合并一次 `update_in`） |
| 取消/丢流后 `chat_busy` 卡住 | `Done`/`Err`/drop 三条路径都收尾（`chat_busy=false`、`chat_reply_note` 更新）；单测覆盖「流被 drop」 |
| `reasoning_effort` 在非推理模型上报错 | 默认值为空（不传字段）；只有用户显式选了才带 |
| `async-openai` 版本 API 变动（`extra_body`、`reasoning_effort` 字段名） | T0.1 引依赖时先写一个最小可编译 demo（`cargo run --bin hppt-export` 不涉及 LLM，所以用 `cargo test` 里的一条「组装请求」单测固定 API 用法） |
| 把 API Key 带进日志/错误 | 错误文本只保留 HTTP 状态码 + `error.message`；新增单测断言错误串里不含 `api_key` 前 8 位 |
| `Cargo.lock` 里已有 reqwest/tokio（由 gpui 栈引入），版本冲突 | 依赖声明不锁小版本（`tokio = "1"`、`async-openai = "0.28"`），构建后看 `cargo tree -d` 是否出现双份 tokio/reqwest，必要时统一 features |

## 7. 改文件清单（预计）

| 文件 | 改动 |
| --- | --- |
| `src/Cargo.toml` / `Cargo.lock` | 加 `async-openai`、`tokio`（rt-multi-thread/macros/time）、`futures-util` |
| `src/src/store.rs` | `AiConfig` 加 `reasoning_effort` / `extra_body` / `stream`；单测（默认值、保留键、旧 JSON 兼容） |
| `src/src/main.rs` | `ai_runtime()`、`ChatEvent`、`ChatClient`、`call_model_stream`、`call_model` 薄封装、`ChatMsg.thinking`、`send_chat_text` 流式消费 + 节流、`render_chat` 思考折叠块、`ai_config_dialog` 三行控件、`ai_profile_apply` 不涉及 |
| `src/README.md` | AI Chat / 配置两节同步（引擎、三个字段、思考折叠、取消口径） |
| `docs/deck-schema.md` | 若提到 `call_model`/`curl` 的段落改成新口径（先 `grep` 确认） |
| `design/plan/README.md` | 索引行：`[wip]llm-streaming-async-openai.md` → ✅ + 日期 |

## 8. 验收命令

```bash
cd src && cargo build && cargo test                    # 62+33 起，新增单测累加
python3 bench/run_all.py                              # 13 项全绿（与 LLM 无关，防误伤）
grep -rn "curl" src/src/*.rs | wc -l                  # 0（P3 之后）
grep -rn "Command::new" src/src/*.rs                  # 不再为 LLM 调用出现
```

## 变更记录

| 日期 | 变更 |
| --- | --- |
| 2026-12-30 | 新建（WIP）：确定走 `async-openai` + 专用 tokio runtime，含流式思考显示与 `reasoning_effort` 开关的 P0–P3 分工。 |
