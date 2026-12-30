# feature/ —— 按 schema 功能归置的样例

这个目录按 **schema 功能**（而不是按脚本类型）归置基准：每个功能一个子目录，里面同时放
**针对该 schema 功能的功能样例**、**样例导出的 HTML** 和 **功能说明**，可以独立打开查看、独立核对。

与 `bench/build/` 的区别：

| | `bench/build/` | `bench/feature/<name>/` |
| --- | --- | --- |
| 内容 | 其余基准的中间产物（deck json / 导出 HTML / 探针页 / 截图） | 该功能的固定样例：deck json + 导出 HTML + 功能说明 |
| 进 git | 否（忽略，每次 `run_all` 重建） | **是**（当作可翻阅的基准与文档） |
| 面向 | 检查脚本的输入 | 人（评审 / 对照 / 查功能怎么用） |

## 目录约定

```
feature/<功能名>/
├── README.md              功能说明：覆盖哪些 schema 字段、每页演示什么、怎么复现
├── <功能名>.hppt.json     功能样例（deck：schema 的最小可读示例）
└── <功能名>.export.html   样例导出的 HTML（双击即可放映，与 GUI「导出」同一套 render）
```

- 生成器仍放在 `bench/decks/`，检查脚本仍放在 `bench/checks/`，报告仍写 `bench/reports/`；
  只是它们**读写这里的文件**（路径通过 `common.py` 的 `feature()` 取）。
- 文件由 `python3 bench/run_all.py` 重写（重新生成 deck → 重新导出 → 重新检查），
  所以改完 schema 后跑一次就能看到样例与导出件同步更新。
- 新增功能：建一个子目录 + 按上面三件套放文件，在下面的索引表里加一行。

## 现有功能

| 功能 | 目录 | schema 字段 | 生成器 | 检查 / 报告 |
| --- | --- | --- | --- | --- |
| 点击顺序与 hover 效果 | [`interaction/`](./interaction/) | `step` / `stepEffect` / `stepMode` / `spotlight` / `focusable` / `focusGroup` / `action` / `states.hover+active` / `transition` / `hoverGroup` / `style.pointer-events` / `autoplay.slides.{order,durations}` | `bench/decks/build_interact_deck.py` | `bench/checks/check_interact.py` → `bench/reports/report-interact.md`（52 项） |

> 交互里的 `goto` / `foldable` 等基础项仍由 `bench/build/s5.export.html`（`decks/build_s5_deck.py`）覆盖，
> 报告见 `bench/reports/report-s5.md`；后续如果要做成 feature 样例，就按上面的三件套挪过来。
