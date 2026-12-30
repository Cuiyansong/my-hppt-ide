# 基准对比报告（参考样例 vs 我们的导出）

- 参考：`/Users/stephencui/Documents/Projects/my-hppt-ide/bench/fixtures/reference-slide.html`
- 我们：`bench/build/bench.export.html`（由 `bench/build/bench.hppt.json` 经 `hppt-export` 生成）

## 结果：26 / 26 项一致

| 项 | 字段 | 参考 | 我们 | 一致 |
| --- | --- | --- | --- | --- |
| 幻灯片数 | `slides` | `25` | `25` | ✅ |
| 页型构成 | `types` | `cover,section,toc,content,content,content,section,content,content,content,section,content,content,section,content,content,content,section,content,content,section,content,content,content,thanks` | `cover,section,toc,content,content,content,section,content,content,content,section,content,content,section,content,content,content,section,content,content,section,content,content,content,thanks` | ✅ |
| 圆点数 | `dots` | `25` | `25` | ✅ |
| 计数器（初始） | `counter` | `1 / 25` | `1 / 25` | ✅ |
| 进度条存在 | `hasProgress` | `True` | `True` | ✅ |
| 进度条宽度（初始） | `progressWidth` | `4%` | `4%` | ✅ |
| 上一页/下一页按钮数 | `navButtons` | `2` | `2` | ✅ |
| 目录按钮存在 | `outlineBtn` | `True` | `True` | ✅ |
| 目录只列章节页（条目数） | `outlineEntries` | `6` | `6` | ✅ |
| 主题按钮存在 | `themeBtn` | `True` | `True` | ✅ |
| 快捷键提示条存在 | `hint` | `True` | `True` | ✅ |
| → → 翻页（+2） | `afterTwoRight` | `3` | `3` | ✅ |
| 翻页后计数器 | `counterAfterNav` | `3 / 25` | `3 / 25` | ✅ |
| O 打开目录 | `outlineOpenByKey` | `True` | `True` | ✅ |
| Esc 关闭目录 | `outlineClosedByEsc` | `True` | `True` | ✅ |
| T 切换主题 | `themeToggled` | `True` | `True` | ✅ |
| End 到最后一页 | `afterEnd` | `25` | `25` | ✅ |
| Home 回第一页 | `afterHome` | `1` | `1` | ✅ |
| 点圆点跳第 7 页 | `afterDotClick` | `7` | `7` | ✅ |
| 点目录第 5 条 → 第 18 页（第 5 个章节页） | `afterOutlineClick` | `18` | `18` | ✅ |
| 播放按钮存在 | `playBtn` | `True` | `True` | ✅ |
| autoStart：载入即播放 | `playingAtStart` | `True` | `True` | ✅ |
| P 键暂停 | `pausedAfterP` | `True` | `True` | ✅ |
| 暂停后不再前进 | `staysPutWhenPaused` | `True` | `True` | ✅ |
| 左 32% 点击回退 | `leftZoneBack` | `1` | `1` | ✅ |
| 右区点击前进 | `rightZoneNext` | `2` | `2` | ✅ |

## 原始观测

| 字段 | 参考 | 我们 |
| --- | --- | --- |
| `activeIndex` | `1` | `1` |
| `afterDotClick` | `7` | `7` |
| `afterEnd` | `25` | `25` |
| `afterHome` | `1` | `1` |
| `afterOutlineClick` | `5` | `18` |
| `afterTwoRight` | `3` | `3` |
| `counter` | `1 / 25` | `1 / 25` |
| `counterAfterNav` | `3 / 25` | `3 / 25` |
| `dbgAfterHome` | `1` | `1` |
| `dbgAfterRight` | `2` | `2` |
| `dots` | `25` | `25` |
| `expected` | `3` | `3` |
| `hasProgress` | `True` | `True` |
| `hint` | `True` | `True` |
| `leftZoneBack` | `1` | `1` |
| `navButtons` | `2` | `2` |
| `outlineBtn` | `True` | `True` |
| `outlineClosedByEsc` | `True` | `True` |
| `outlineEntries` | `25` | `6` |
| `outlineOpenByKey` | `True` | `True` |
| `pausedAfterP` | `True` | `True` |
| `playBtn` | `True` | `True` |
| `playingAtStart` | `True` | `True` |
| `progressWidth` | `4%` | `4%` |
| `rightZoneNext` | `2` | `2` |
| `slides` | `25` | `25` |
| `staysPutWhenPaused` | `True` | `True` |
| `themeBtn` | `True` | `True` |
| `themeToggle` | `dark → light` | `dark → light` |
| `themeToggled` | `True` | `True` |
| `types` | `cover,section,toc,content,content,content,section,content,content,content,section,content,content,section,content,content,content,section,content,content,section,content,content,content,thanks` | `cover,section,toc,content,content,content,section,content,content,content,section,content,content,section,content,content,content,section,content,content,section,content,content,content,thanks` |
