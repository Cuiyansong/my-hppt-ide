# S5 检查报告（action / foldable / states + 触摸滑动 + 左区回退）

- 目标：`bench/build/s5.export.html`（`bench/build/s5.hppt.json`）
## 结果：31 / 31 通过

| 检查 | 字段 | 期望 | 实际 | 结果 |
| --- | --- | --- | --- | --- |
| 起始在第 1 页 | `start` | `1` | `1` | ✅ |
| 点卡片文字 → 组内两元素都 active | `focus1_active` | `['s1-c1-bg', 's1-c1-t']` | `['s1-c1-bg', 's1-c1-t']` | ✅ |
| 聚焦时页加 spotlight | `focus1_spotlight` | `True` | `True` | ✅ |
| 其它卡片淡化到 .34 | `focus1_otherOpacity` | `0.34` | `0.34` | ✅ |
| 换点 B → 只 B 组 active | `focus2_active` | `['s1-c2-bg', 's1-c2-t']` | `['s1-c2-bg', 's1-c2-t']` | ✅ |
| A 的 active 已清除 | `focus2_prevCleared` | `True` | `True` | ✅ |
| 再点 B → 取消聚焦 | `focus3_active` | `[]` | `[]` | ✅ |
| 取消后 spotlight 关闭 | `focus3_spotlightOff` | `True` | `True` | ✅ |
| 取消后不透明度回到 1 | `focus3_opacityBack` | `1.0` | `1` | ✅ |
| 右区空白点击 → 下一页 | `afterBlankClickTo2` | `2` | `2` | ✅ |
| Home 后 → 前进到 s2 | `atS2` | `2` | `2` | ✅ |
| 点 goto 元素 → 跳到第 3 页 | `afterGoto` | `3` | `3` | ✅ |
| 折叠目标初始带 fold-hidden | `fold_hiddenAtStart` | `True` | `True` | ✅ |
| 折叠目标初始 display:none | `fold_visibleAtStart` | `none` | `none` | ✅ |
| 点折叠开关 → 展开 | `fold_afterClick_hidden` | `False` | `False` | ✅ |
| 展开后文案变「收起 ▲」 | `fold_afterClick_label` | `收起 ▲` | `收起 ▲` | ✅ |
| 展开后可见（display 不再是 none） | `fold_afterClick_visible` | `True` | `True` | ✅ |
| 再点 → 收回 | `fold_afterSecond_hidden` | `True` | `True` | ✅ |
| 收回后文案变「展开更多 ▼」 | `fold_afterSecond_label` | `展开更多 ▼` | `展开更多 ▼` | ✅ |
| :hover 规则已生成 | `hasHoverRule` | `True` | `True` | ✅ |
| .active 规则已生成 | `hasActiveRule` | `True` | `True` | ✅ |
| 元素带 transition（含属性列表） | `hasStateTransition` | `True` | `True` | ✅ |
| .active 规则真的生效（box-shadow） | `activeRuleApplied` | `True` | `True` | ✅ |
| 第 1 页左区点击不动 | `leftClickAtFirst` | `1` | `1` | ✅ |
| 右区点击 → 下一页 | `rightClickFromFirst` | `2` | `2` | ✅ |
| 左区点击 → 上一页 | `leftClickBack` | `1` | `1` | ✅ |
| 中间 50% 点击 → 下一页 | `midClickForward` | `2` | `2` | ✅ |
| 滑动手势前后：起点 1 | `swipe_start` | `1` | `1` | ✅ |
| 左滑 → 下一页 | `swipe_left` | `2` | `2` | ✅ |
| 右滑 → 上一页 | `swipe_right` | `1` | `1` | ✅ |
| 小距离滑动不翻页 | `swipe_small` | `1` | `1` | ✅ |

## 原始观测

| 字段 | 值 |
| --- | --- |
| `activeRuleApplied` | `True` |
| `afterBlankClickTo2` | `2` |
| `afterGoto` | `3` |
| `atS2` | `2` |
| `focus1_active` | `['s1-c1-bg', 's1-c1-t']` |
| `focus1_otherOpacity` | `0.34` |
| `focus1_spotlight` | `True` |
| `focus2_active` | `['s1-c2-bg', 's1-c2-t']` |
| `focus2_prevCleared` | `True` |
| `focus3_active` | `[]` |
| `focus3_opacityBack` | `1` |
| `focus3_spotlightOff` | `True` |
| `fold_afterClick_display` | `flex` |
| `fold_afterClick_hidden` | `False` |
| `fold_afterClick_label` | `收起 ▲` |
| `fold_afterClick_visible` | `True` |
| `fold_afterSecond_hidden` | `True` |
| `fold_afterSecond_label` | `展开更多 ▼` |
| `fold_hiddenAtStart` | `True` |
| `fold_visibleAtStart` | `none` |
| `hasActiveRule` | `True` |
| `hasHoverRule` | `True` |
| `hasStateTransition` | `True` |
| `leftClickAtFirst` | `1` |
| `leftClickBack` | `1` |
| `midClickForward` | `2` |
| `rightClickFromFirst` | `2` |
| `start` | `1` |
| `swipe_left` | `2` |
| `swipe_right` | `1` |
| `swipe_small` | `1` |
| `swipe_start` | `1` |
