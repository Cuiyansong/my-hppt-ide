# 需求与设计文档

开发过程中的**需求文档**与**设计文档**统一存放在本目录。技术规范（schema 等）留在 `docs/`。

## 目录约定

| 目录 | 内容 | 典型文档 |
| --- | --- | --- |
| `requirements/` | 需求相关：功能调研、竞品盘点、差距分析、假设验证、路线图 | 要做什么、为什么做、优先级 |
| `designs/` | 设计相关：方案规划、架构/交互设计、取舍与风险 | 怎么做、为什么这么做 |
| `plan/` | 实施清单：可勾选的任务清单（WBS），与 `designs/` 一一对应，带验收与门禁 | 先做什么、怎么验收 |

- 机器可读的规范与数据（如 `docs/deck.schema.json`）放 `docs/`，不放进本目录。
- 文件名用小写连字符（`design-schemes-plan.md`），一篇文档一个主题，只新增不覆盖历史结论；结论变更写在文档顶部的「结论先行」区块。

## 索引

### 需求（`requirements/`）

- [ppt-editor-feature-research.md](./requirements/ppt-editor-feature-research.md) — PPT 类编辑器功能调研与规划：9 个功能域、约 130 条能力、Phase 0–8 路线图。
- [interactive-slides-gap.md](./requirements/interactive-slides-gap.md) — 参考交互式幻灯片文件的功能盘点、与现有实现的能力差距、schema 增补提案。
- [assumption-validation.md](./requirements/assumption-validation.md) — 架构假设 A1–A4 的最小原型验证报告（结论：全部成立，A1 部分成立并推翻原生覆盖层设想）。
- [background-motion-research.md](./requirements/background-motion-research.md) — 动态背景与流动光效调研：CSS-only（`@keyframes` + 伪元素）为首选、主题档 `design.motion` + 三个内置类、四条硬闸门（reduced-motion / 非当前页 / 打印 / 编辑态）、`getAnimations()` 冻结规则（已实测）。
- [shape-drawing-research.md](./requirements/shape-drawing-research.md) — 图形绘制（形状/线条/图标）技术调研：CSS 形状 vs 内联 SVG vs data-URI vs canvas 的对比与结论（含安全白名单、交互、数据模型、分阶段与 7 条待验假设，A1/A2 已实测）。
- [outline-mode-plan.md](./requirements/outline-mode-plan.md) — 「新建 PPT 概要」模式的实施计划与已确认决策（已实现的最小版本）。
- [image-element-research.md](./requirements/image-element-research.md) — 图片元素调研：格式支持矩阵（png/jpg/gif/svg/webp…）、存储方案对比（**Q1 拍板：字节进 `hppt.json` 的 `deck.assets` 表 + `asset:<hash>` 引用，工程保持单文件、上下文剔除 base64**）、体积与安全面（Q2–Q4 已拍板）、4 条待验假设。

### 设计（`designs/`）

- [design-schemes-plan.md](./designs/design-schemes-plan.md) — 多套可切换观感方案（Design Schemes）的术语、schema 与渲染设计。
- [outline-editor-design.md](./designs/outline-editor-design.md) — 大纲的数据模型（`deck.outline`）、Markdown 方言解析/反序列化、同步计划 `plan_sync`/`apply_sync`、视图与 AI 对话设计、风险与分阶段实施。
- [three-stage-flow.md](./designs/three-stage-flow.md) — 三阶段流程（① 概要 → ② schema 拖拽编辑 → ③ 预览导出）：产物链、`Stage` 状态机、统一外壳与阶段条、WebView 显隐单点化、分阶段实施计划。
- [image-element-design.md](./designs/image-element-design.md) — 图片元素设计：`Props::Image` 模型、`deck.assets` 内联资产表（`prune_assets` 剪枝、`Arc<str>` 让 undo 快照不拷 base64）、`<img>` 沙箱安全面、编辑器插入/等比缩放/位置交互、ops 与上下文剔 base64、P0–P3 分阶段与验收。

### 实施清单（`plan/`）

- [three-stage-flow-tasks.md](./plan/three-stage-flow-tasks.md) — 三阶段流程的 26 项任务清单（P0–P4，每期有门禁、验收命令、风险与回滚）。
- [image-element-tasks.md](./plan/image-element-tasks.md) — 图片元素的 21 项任务清单（P0 模型/资产/渲染 → P1 交互 → P2 清理 → P3 可选）· ✅ 19/21 完成（2026-12-31）
- [`[wip]llm-streaming-async-openai.md`](./plan/%5Bwip%5Dllm-streaming-async-openai.md) — 🚧 WIP：把 `call_model` 的 `curl` 换成 `async-openai`（专用 tokio runtime），加流式「思考过程」显示与 `reasoning_effort` / `extra_body` 配置（P0–P3 分工、验收与风险）。

## 相关

- [docs/deck-schema.md](../docs/deck-schema.md) — 工程文件 JSON Schema 技术规范（真相来源：`gpui-demo/src/{model,render}.rs`）。
