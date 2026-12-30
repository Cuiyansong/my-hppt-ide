# interaction —— 点击顺序与 hover 效果

本目录是 **交互类 schema 字段**的功能样例：

| 文件 | 说明 |
| --- | --- |
| `interact.hppt.json` | 功能样例 deck（6 页），字段用法的最小可读示例 |
| `interact.export.html` | 样例导出的 HTML（双击即可放映，与 GUI「导出」走同一个 `render::export_document`） |

- 生成器：`bench/decks/build_interact_deck.py`
- 检查：`bench/checks/check_interact.py`（**52 项**）→ `bench/reports/report-interact.md`
- 三条命令可从零复现：

```bash
python3 bench/decks/build_interact_deck.py      # → interact.hppt.json
cd src && cargo run --bin hppt-export -- ../bench/feature/interaction/interact.hppt.json ../bench/feature/interaction/interact.export.html && cd ..
python3 bench/checks/check_interact.py          # → bench/reports/report-interact.md
```

## 覆盖的 schema 字段

| 字段 | 作用 | 见哪一页 |
| --- | --- | --- |
| `element.step` | 把元素编进第 N 步（同 step 号的元素算一组） | s1, s2, s5 |
| `element.stepEffect` | 该组的出现效果：`fade-up` / `fade` / `none` | s1 |
| `slide.stepMode` | `reveal`（逐个出现）/ `focus`（全在场再逐组高亮） | s1, s2, s5 |
| `slide.spotlight` | 高亮一组时把其余淡化到 `.34` | s2, s4 |
| `element.focusable` + `focusGroup` | 可点击聚焦；同组元素一起 `.active`，点第二次取消 | s2, s4 |
| `element.action = focus` | 点击触发聚焦（扁平模型下代替参考实现的父子卡片） | s4 |
| `element.states.hover` / `states.active` | hover / 选中态样式，落到 CSS `:hover` 与 `.active` | s3, s4, s6 |
| `element.transition` | 过渡时长/缓动/属性列表（`properties`） | s3, s4, s6 |
| `element.hoverGroup` | hover 整组联动（导出成 `:has()` 选择器），决定「鼠标落在文字上卡片要不要也亮」 | s6 |
| `element.style.pointer-events` | `none` 时鼠标穿透文字，hover 落到下层卡片 | s6 |
| `autoplay.slides.<id>.order` / `durations` | 自动播放顺序与每步时长可覆盖（不按自然步号） | s5 |

## 每一页演示什么

| 页 | id | 演示 |
| --- | --- | --- |
| 1 | `s1` | **reveal 点击顺序**：4 组要点按 step 1→4 依次出现，`stepEffect` 交替 `fade-up` / `fade` / `none`；起始全隐藏，走完 4 步再按 `→` 才翻页 |
| 2 | `s2` | **focus 点击顺序**：3 张指标卡，进入即全部在场；每按一次 `→` 只高亮一组（底 + 数值 + 文案共 3 个元素），其余淡化到 `.34` |
| 3 | `s3` | **hover 效果合集**：位移+描边 / 放大 `scale(1.03)` / 外发光 / 换底色，外加文字 hover（变色 + 下划线）；过渡 220ms。文字放在卡片**下方**不重叠——扁平模型里 hover 只作用在元素自己身上 |
| 4 | `s6` | **hover 聚焦层级**三选一：A `hoverGroup` 同组联动（`:has()`）；B 文字 `pointer-events:none` 让鼠标穿透到卡片；C 不分组，只有鼠标下面那个元素自己变 |
| 5 | `s4` | **点击联动 + hover**：3 张卡片 `action=focus` + 各自 `focusGroup`，点卡片（底或文字都行）整张一起 `.active`、其余淡化；再点取消 |
| 6 | `s5` | **自动播放顺序覆盖**：`order=[3,1,2]`、`durations=[2.5,2.0,2.0]` —— 按 `P` 先出 step 3，再 step 1、step 2，末页播完自动停 |

（deck 里的页序就是 `s1, s2, s3, s6, s4, s5`；`s6` 是后来插入的 hover 层级页，id 没有重排。）

## 已知边界

- **hover 只作用在元素自己身上**：文字压在卡片上会挡住卡片的 hover。要「整卡一起亮」用 `hoverGroup`（s6-A），
  要让文字不挡鼠标用 `style.pointer-events: none`（s6-B）。
- 检查里的 `:hover` 规则是**读 CSS 文本**验证的（headless 下不能真的悬停），
  点击/自动播放则是派发真实事件后读 DOM 状态。
- headless 的虚拟时间不推进 CSS 过渡，所以探针先读过渡参数，再注入
  `*{transition:none!important}` 只测最终态。
