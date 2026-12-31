# design/plan/ — 实施清单（可勾选的任务清单）

本目录放**可执行的任务清单**（WBS），与 `design/designs/` 的设计文档一一对应：

| 文件 | 对应设计 | 状态 |
| --- | --- | --- |
| [three-stage-flow-tasks.md](./three-stage-flow-tasks.md) | `design/designs/three-stage-flow.md` | ✅ 已完成（26/26，2026-12-30） |
| [image-element-tasks.md](./image-element-tasks.md) | `design/designs/image-element-design.md` | ✅ 已完成（19/21：T3.2 决定不做、T3.4 另开文档，2026-12-31） |
| [`[wip]llm-streaming-async-openai.md`](./%5Bwip%5Dllm-streaming-async-openai.md) | 无（工程实施项：换 LLM 客户端） | 🚧 WIP（仅规划，未开工，2026-12-30） |

## 约定

- 任务编号 `T<期>.<序号>`（如 `T1.3`），与设计文档 §9 的 `P0`–`P4` 一一对应。
- 勾选规则：**只有验收项全过才勾**；勾选时在同一行的末尾补上日期（`✅ 2026-01-06`）。
- 每期结束有一个「门禁（Gate）」：门禁不过不进下一期。
- 清单是执行记录：开工前不改设计，执行中发现设计要改，先改 `design/` 并在本清单的「变更记录」追加一行。
- 每完成一期，在此处与上级的 `design/README.md` 同步状态。
