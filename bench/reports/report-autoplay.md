# S3 检查报告（autoplay）

- 目标：`bench/build/steps.export.html`（`bench/build/steps.hppt.json`：defaultDuration 0.6 / slideDelay 0.3 / s2.focus）
## 结果：20 / 20 通过

| 检查 | 字段 | 期望 | 实际 | 结果 |
| --- | --- | --- | --- | --- |
| 播放按钮存在 | `playBtn` | `True` | `True` | ✅ |
| 载入时不自动播放（autoStart=false） | `playingAtLoad` | `False` | `False` | ✅ |
| 闲置 1.2s 仍停在第 1 页 | `slideAfterIdle` | `1` | `1` | ✅ |
| 闲置时没有步骤被显示 | `shownAfterIdle` | `0` | `0` | ✅ |
| 按 P 开始播放 | `playingAfterP` | `True` | `True` | ✅ |
| 按 P 立即亮第 1 组（2 个元素） | `afterFirstStep` | `[1, 2]` | `[1, 2]` | ✅ |
| 0.7s 后：亮第 2 组（4 个） | `afterSecondStep` | `[1, 4]` | `[1, 4]` | ✅ |
| 再 0.7s：亮第 3 组（6 个） | `afterThirdStep` | `[1, 6]` | `[1, 6]` | ✅ |
| 走完 + slideDelay → 自动翻到第 2 页 | `advancedTo` | `2` | `2` | ✅ |
| focus 页进入即全部在场 | `p2AllShown` | `6` | `6` | ✅ |
| 第 2 页 step 模式为 focus | `p2Mode` | `focus` | `focus` | ✅ |
| focus 轮播：高亮 1 组（2 个元素） | `p2ActiveAfterOne` | `2` | `2` | ✅ |
| 轮播时仍停在第 2 页 | `p2StillOnP2` | `2` | `2` | ✅ |
| 再按 P 暂停 | `playingAfterPause` | `False` | `False` | ✅ |
| 暂停 2s 内完全不动 | `frozenWhilePaused` | `True` | `True` | ✅ |
| 再按 P 恢复播放 | `playingAfterResume` | `True` | `True` | ✅ |
| 跑到底：停在第 3 页 | `finalSlide` | `3` | `3` | ✅ |
| 到末页自动停止 | `stoppedAtEnd` | `True` | `True` | ✅ |
| 手动 ← 打断播放并回到第 2 页 | `afterManualNav` | `[2, False]` | `[2, False]` | ✅ |
| 圆点跳页也停止播放 | `afterDotJump` | `[3, False]` | `[3, False]` | ✅ |

## 原始观测

| 字段 | 值 |
| --- | --- |
| `advancedTo` | `2` |
| `afterDotJump` | `[3, False]` |
| `afterFirstStep` | `[1, 2]` |
| `afterManualNav` | `[2, False]` |
| `afterSecondStep` | `[1, 4]` |
| `afterThirdStep` | `[1, 6]` |
| `finalSlide` | `3` |
| `frozenWhilePaused` | `True` |
| `p2ActiveAfterOne` | `2` |
| `p2AllShown` | `6` |
| `p2Mode` | `focus` |
| `p2StillOnP2` | `2` |
| `playBtn` | `True` |
| `playingAfterP` | `True` |
| `playingAfterPause` | `False` |
| `playingAfterResume` | `True` |
| `playingAtLoad` | `False` |
| `shownAfterIdle` | `0` |
| `slideAfterIdle` | `1` |
| `stoppedAtEnd` | `True` |
