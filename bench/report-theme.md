# S4 检查报告（theme.mode / remember / 首屏防闪）

- 变体 A：`mode=light, remember=true`；变体 B：`mode=light, remember=false`（都基于 steps deck）
## 结果：17 / 17 通过

| 检查 | 字段 | 期望 | 实际 | 结果 |
| --- | --- | --- | --- | --- |
| A: 载入即 mode=light | `a_themeAtLoad` | `light` | `light` | ✅ |
| A: light 的 --bg 生效 | `a_bgAtLoad` | `#f5f8fd` | `#f5f8fd` | ✅ |
| A: chrome 背景跟随 light | `a_chromeBgAtLoad` | `rgba(255, 255, 255, 0.88)` | `rgba(255, 255, 255, 0.88)` | ✅ |
| A: 载入时未写 localStorage | `a_storedAtLoad` | `None` | `None` | ✅ |
| A: 按 T 切到下一个方案 | `a_themeAfterT` | `jbf-blue` | `jbf-blue` | ✅ |
| A: 切换后写入 localStorage | `a_storedAfterT` | `jbf-blue` | `jbf-blue` | ✅ |
| A: 按钮图标跟随（切换后不是旧图标） | `a_btnChanged` | `True` | `True` | ✅ |
| A: 重新打开 → 记住切过的方案 | `a_themeOnReload` | `jbf-blue` | `jbf-blue` | ✅ |
| A: 重新打开 → --bg 跟着方案走 | `a_bgChangedFromDark` | `True` | `True` | ✅ |
| A: 再按 T 继续循环 | `a_themeBack` | `jbf-dark` | `jbf-dark` | ✅ |
| A: 再写回 localStorage | `a_storedBack` | `jbf-dark` | `jbf-dark` | ✅ |
| B: 载入 mode=light | `b_themeAtLoad` | `light` | `light` | ✅ |
| B: 按 T 切到下一个方案 | `b_themeAfterT` | `jbf-blue` | `jbf-blue` | ✅ |
| B: remember=false 不写 localStorage | `b_storedAfterT` | `None` | `None` | ✅ |
| B: 重新打开回到 mode=light | `b_themeOnReload` | `light` | `light` | ✅ |
| head 内有防闪脚本 | `bootScriptInHead` | `True` | `True` | ✅ |
| <html> 带 data-theme | `htmlHasDataTheme` | `True` | `True` | ✅ |

## 原始观测

| 字段 | 值 |
| --- | --- |
| `a_backExpected` | `jbf-dark` |
| `a_bgAtLoad` | `#f5f8fd` |
| `a_bgChangedFromDark` | `True` |
| `a_bgOnReload` | `#FFFFFF` |
| `a_btnAfterT` | `◑` |
| `a_btnChanged` | `True` |
| `a_chromeBgAtLoad` | `rgba(255, 255, 255, 0.88)` |
| `a_nextExpected` | `jbf-blue` |
| `a_storedAfterT` | `jbf-blue` |
| `a_storedAtLoad` | `None` |
| `a_storedBack` | `jbf-dark` |
| `a_themeAfterT` | `jbf-blue` |
| `a_themeAtLoad` | `light` |
| `a_themeBack` | `jbf-dark` |
| `a_themeOnReload` | `jbf-blue` |
| `b_nextExpected` | `jbf-blue` |
| `b_storedAfterT` | `None` |
| `b_themeAfterT` | `jbf-blue` |
| `b_themeAtLoad` | `light` |
| `b_themeOnReload` | `light` |
| `bootScriptInHead` | `True` |
| `htmlHasDataTheme` | `True` |
| `schemes` | `['dark', 'light', 'jbf-blue', 'jbf-dark']` |
