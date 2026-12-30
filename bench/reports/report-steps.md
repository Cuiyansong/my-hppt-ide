# S2 检查报告（transition / stepMode / spotlight）

- 目标：`bench/build/steps.export.html`（由 `bench/build/steps.hppt.json` 导出）
## 结果：30 / 30 通过

| 检查 | 字段 | 期望 | 实际 | 结果 |
| --- | --- | --- | --- | --- |
| 过渡时长 = 340ms×3 | `transitionDuration` | `0.34s, 0.34s, 0.34s` | `0.34s, 0.34s, 0.34s` | ✅ |
| 过渡属性含 transform | `transitionProperty` | `含 transform+opacity` | `opacity, transform, visibility` | ✅ |
| --t-dist = 14px | `tDist` | `14px` | `14px` | ✅ |
| reveal：起始 0 个 shown | `p1_shownAtStart` | `0` | `0` | ✅ |
| reveal：起始 opacity 0 | `p1_opacityAtStart` | `0` | `0` | ✅ |
| reveal：→1 步后 2 个 shown 且不翻页 | `p1_shownAfter1` | `2` | `2` | ✅ |
| reveal：→1 步后停在第 1 页 | `p1_indexAfter1` | `1` | `1` | ✅ |
| reveal：→1 步后 opacity 变 1 | `p1_opacityAfter1` | `1` | `1` | ✅ |
| reveal：→2 步后 4 个 shown | `p1_shownAfter2` | `4` | `4` | ✅ |
| reveal：→3 步后 6 个 shown | `p1_shownAfter3` | `6` | `6` | ✅ |
| reveal：走完再 → 翻到第 2 页 | `afterRevealDone` | `2` | `2` | ✅ |
| focus：进入即 6 个全在场 | `p2_shownAtStart` | `6` | `6` | ✅ |
| focus：进入时 0 个 active | `p2_activeAtStart` | `0` | `0` | ✅ |
| focus：进入时不淡化 | `p2_dimmedAtStart` | `0` | `0` | ✅ |
| focus：→1 步后 2 个 active | `p2_activeAfter1` | `2` | `2` | ✅ |
| focus：→1 步后其余 4 个淡化 | `p2_dimmedAfter1` | `4` | `4` | ✅ |
| focus：→1 步后仍停在第 2 页 | `p2_indexAfter1` | `2` | `2` | ✅ |
| focus：→2 步后仍是 2 个 active | `p2_activeAfter2` | `2` | `2` | ✅ |
| focus：走完再 → 翻到第 3 页 | `afterFocusDone` | `3` | `3` | ✅ |
| ← 回第 2 页 | `backIndex` | `2` | `2` | ✅ |
| ← 进入页带 from-top | `backFromTop` | `True` | `True` | ✅ |
| focus 页进入即全部在场 | `backShown` | `6` | `6` | ✅ |
| 再 ← 回第 1 页 | `backToP1Index` | `1` | `1` | ✅ |
| reveal 页回退后重置为 0 shown | `backToP1Shown` | `0` | `0` | ✅ |
| reveal：亮 2 步后 ← 只退一步（4→2） | `p1_shownAfterBack` | `2` | `2` | ✅ |
| reveal：← 退步骤不翻页 | `p1_indexAfterBack` | `1` | `1` | ✅ |
| End 到第 3 页 | `endIndex` | `3` | `3` | ✅ |
| 普通页无步骤 | `p3_stepTotal` | `0` | `0` | ✅ |
| 末页再 → 不动 | `stayOnLast` | `3` | `3` | ✅ |
| 末页 ← 回第 2 页 | `leftFromLast` | `2` | `2` | ✅ |

## 原始观测

| 字段 | 值 |
| --- | --- |
| `afterFocusDone` | `3` |
| `afterRevealDone` | `2` |
| `backFromTop` | `True` |
| `backIndex` | `2` |
| `backShown` | `6` |
| `backToP1Index` | `1` |
| `backToP1Shown` | `0` |
| `endIndex` | `3` |
| `leftFromLast` | `2` |
| `p1_index` | `1` |
| `p1_indexAfter1` | `1` |
| `p1_indexAfterBack` | `1` |
| `p1_opacityAfter1` | `1` |
| `p1_opacityAtStart` | `0` |
| `p1_shownAfter1` | `2` |
| `p1_shownAfter2` | `4` |
| `p1_shownAfter3` | `6` |
| `p1_shownAfterBack` | `2` |
| `p1_shownAtStart` | `0` |
| `p1_shownBeforeBack` | `4` |
| `p1_stepTotal` | `6` |
| `p2_activeAfter1` | `2` |
| `p2_activeAfter2` | `2` |
| `p2_activeAtStart` | `0` |
| `p2_dimmedAfter1` | `4` |
| `p2_dimmedAtStart` | `0` |
| `p2_indexAfter1` | `2` |
| `p2_shownAtStart` | `6` |
| `p2_stepTotal` | `6` |
| `p3_stepTotal` | `0` |
| `slideHasStepsModeClass` | `True` |
| `stayOnLast` | `3` |
| `tDist` | `14px` |
| `transitionDuration` | `0.34s, 0.34s, 0.34s` |
| `transitionProperty` | `opacity, transform, visibility` |
