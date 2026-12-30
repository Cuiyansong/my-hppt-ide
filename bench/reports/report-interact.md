# 点击顺序 + hover 效果检查报告（interact deck）

- 目标：`bench/feature/interaction/interact.export.html`（由 `bench/feature/interaction/interact.hppt.json` 导出）
## 结果：52 / 52 通过

| 检查 | 字段 | 期望 | 实际 | 结果 |
| --- | --- | --- | --- | --- |
| deck 共 6 页 | `slideCount` | `6` | `6` | ✅ |
| 页序 s1,s2,s3,s6,s4,s5 | `slideIds` | `['s1', 's2', 's3', 's6', 's4', 's5']` | `['s1', 's2', 's3', 's6', 's4', 's5']` | ✅ |
| s1 stepEffect 依次 fade-up/fade/none/fade-up | `s1_stepEffect` | `['fade-up', 'fade', 'none', 'fade-up']` | `['fade-up', 'fade', 'none', 'fade-up']` | ✅ |
| s1 有 12 个步骤元素（4 组 × 3） | `s1_stepTotal` | `12` | `12` | ✅ |
| reveal：起始 0 个 shown | `s1_shownAtStart` | `0` | `0` | ✅ |
| reveal：→1 步只亮第 1 组（3 个） | `s1_shownAfter1` | `['s1-b1', 's1-h1', 's1-s1']` | `['s1-b1', 's1-h1', 's1-s1']` | ✅ |
| reveal：→1 步不翻页 | `s1_indexAfter1` | `1` | `1` | ✅ |
| reveal：当前组带 .step-current | `s1_stepCurrent` | `True` | `True` | ✅ |
| reveal：→4 步全部 12 个 shown | `s1_shownAfter4` | `12` | `12` | ✅ |
| reveal：走完再 → 翻到第 2 页 | `s1_afterDone` | `2` | `2` | ✅ |
| s2 有 9 个步骤元素（3 卡 × 3） | `s2_steps` | `9` | `9` | ✅ |
| focus：进入即 9 个全在场 | `s2_shownAtStart` | `9` | `9` | ✅ |
| focus：进入时 0 个 active | `s2_activeAtStart` | `0` | `0` | ✅ |
| focus：→1 步高亮第 1 组（3 个） | `s2_activeAfter1` | `['s2-c1', 's2-l1', 's2-v1']` | `['s2-c1', 's2-l1', 's2-v1']` | ✅ |
| focus：→1 步其余 6 个淡化 | `s2_dimmedAfter1` | `6` | `6` | ✅ |
| focus：淡化到 .34 | `s2_dimOpacity` | `0.34` | `0.34` | ✅ |
| focus：页面带 .spotlight | `s2_spotlight` | `True` | `True` | ✅ |
| focus：→1 步不翻页 | `s2_indexAfter1` | `2` | `2` | ✅ |
| s3 #1 hover：位移 + 描边 | `s3_h1_hover` | `True` | `True` | ✅ |
| s3 #2 hover：scale(1.03) | `s3_h2_hover` | `True` | `True` | ✅ |
| s3 #3 hover：外发光 | `s3_h3_hover` | `True` | `True` | ✅ |
| s3 #4 hover：换底色 | `s3_h4_hover` | `True` | `True` | ✅ |
| s3 文字 hover：变色 + 下划线 | `s3_link_hover` | `True` | `True` | ✅ |
| s3 transition 220ms 落到 CSS | `s3_transition` | `True` | `True` | ✅ |
| s6 A：hoverGroup 3 个元素同组 | `ha_hoverGroups` | `3` | `3` | ✅ |
| s6 A：底带 data-hover-group=hc-a | `ha_hasGroupAttrOnBg` | `hc-a` | `hc-a` | ✅ |
| s6 A：`:has()` 让文字 hover 也点亮底 | `s3_hasHoverGroup` | `True` | `True` | ✅ |
| s6 A：`:has()` 让组内文字一起变色 | `ha_bgHoverViaHas` | `True` | `True` | ✅ |
| s6 A：文字自己也有 hover 规则 | `ha_textHoverRule` | `True` | `True` | ✅ |
| s6 B：文字 pointer-events = none | `hb_pointerEventsText` | `none` | `none` | ✅ |
| s6 B：卡片底仍接鼠标 | `hb_pointerEventsBg` | `auto` | `auto` | ✅ |
| s6 B：hover 规则落在卡片底上 | `hb_bgHoverRule` | `True` | `True` | ✅ |
| s6 C：文字不分组 | `hc_noGroupAttr` | `None` | `None` | ✅ |
| s6 C：只有卡片底有 hover 规则 | `hc_cBgHoverRule` | `True` | `True` | ✅ |
| s6 C：文字没有 hover 规则 | `hc_textNoHoverRule` | `False` | `False` | ✅ |
| s4 圆点跳到第 5 页 | `s4_index` | `5` | `5` | ✅ |
| s4 进入时不 spotlight | `s4_spotlightAtStart` | `False` | `False` | ✅ |
| s4 点卡片文字 → 底 + 文字一起 active | `s4_activeAfterClick` | `['s4-bg1', 's4-tx1']` | `['s4-bg1', 's4-tx1']` | ✅ |
| s4 其它卡片淡化到 .34 | `s4_otherOpacity` | `0.34` | `0.34` | ✅ |
| s4 点击后 spotlight 开 | `s4_spotlight` | `True` | `True` | ✅ |
| s4 hover 规则（translateY -2px） | `s4_hoverRule` | `True` | `True` | ✅ |
| s4 active 规则（box-shadow） | `s4_activeRule` | `True` | `True` | ✅ |
| s4 active 真的生效（算出青色阴影） | `s4_activeApplied` | `True` | `True` | ✅ |
| s4 换点卡片 B → B 组 active | `s4_activeAfterSecond` | `['s4-bg2', 's4-tx2']` | `['s4-bg2', 's4-tx2']` | ✅ |
| s4 卡片 A 的 active 被清掉 | `s4_prevCleared` | `True` | `True` | ✅ |
| s4 再点 B → 取消 active | `s4_activeAfterCancel` | `0` | `0` | ✅ |
| s4 取消后 spotlight 关闭 | `s4_spotlightOff` | `True` | `True` | ✅ |
| s5 圆点跳到第 6 页 | `s5_index` | `6` | `6` | ✅ |
| s5 order=[3,1,2]：先播 step 3 | `s5_first` | `['s5-b3', 's5-t3']` | `['s5-b3', 's5-t3']` | ✅ |
| s5 2.5s 后接着播 step 1（累积 4 个） | `s5_second` | `['s5-b1', 's5-b3', 's5-t1', 's5-t3']` | `['s5-b1', 's5-b3', 's5-t1', 's5-t3']` | ✅ |
| s5 再 2.0s 后接着播 step 2（累积 6 个） | `s5_third` | `['s5-b1', 's5-b2', 's5-b3', 's5-t1', 's5-t2', 's5-t3']` | `['s5-b1', 's5-b2', 's5-b3', 's5-t1', 's5-t2', 's5-t3']` | ✅ |
| s5 末页播完自动停 | `s5_playingAtEnd` | `False` | `False` | ✅ |

## 原始观测

| 字段 | 值 |
| --- | --- |
| `ha_bgHoverViaHas` | `True` |
| `ha_hasGroupAttrOnBg` | `hc-a` |
| `ha_hoverGroups` | `3` |
| `ha_textHoverRule` | `True` |
| `hb_bgHoverRule` | `True` |
| `hb_pointerEventsBg` | `auto` |
| `hb_pointerEventsText` | `none` |
| `hc_cBgHoverRule` | `True` |
| `hc_noGroupAttr` | `None` |
| `hc_textNoHoverRule` | `False` |
| `s1_afterDone` | `2` |
| `s1_indexAfter1` | `1` |
| `s1_shownAfter1` | `['s1-b1', 's1-h1', 's1-s1']` |
| `s1_shownAfter4` | `12` |
| `s1_shownAtStart` | `0` |
| `s1_stepCurrent` | `True` |
| `s1_stepEffect` | `['fade-up', 'fade', 'none', 'fade-up']` |
| `s1_stepTotal` | `12` |
| `s2_activeAfter1` | `['s2-c1', 's2-l1', 's2-v1']` |
| `s2_activeAtStart` | `0` |
| `s2_dimOpacity` | `0.34` |
| `s2_dimmedAfter1` | `6` |
| `s2_indexAfter1` | `2` |
| `s2_shownAtStart` | `9` |
| `s2_spotlight` | `True` |
| `s2_steps` | `9` |
| `s3_h1_hover` | `True` |
| `s3_h2_hover` | `True` |
| `s3_h3_hover` | `True` |
| `s3_h4_hover` | `True` |
| `s3_hasHoverGroup` | `True` |
| `s3_link_hover` | `True` |
| `s3_transition` | `True` |
| `s4_activeAfterCancel` | `0` |
| `s4_activeAfterClick` | `['s4-bg1', 's4-tx1']` |
| `s4_activeAfterSecond` | `['s4-bg2', 's4-tx2']` |
| `s4_activeApplied` | `True` |
| `s4_activeRule` | `True` |
| `s4_hoverRule` | `True` |
| `s4_index` | `5` |
| `s4_otherOpacity` | `0.34` |
| `s4_prevCleared` | `True` |
| `s4_spotlight` | `True` |
| `s4_spotlightAtStart` | `False` |
| `s4_spotlightOff` | `True` |
| `s5_first` | `['s5-b3', 's5-t3']` |
| `s5_index` | `6` |
| `s5_playingAtEnd` | `False` |
| `s5_second` | `['s5-b1', 's5-b3', 's5-t1', 's5-t3']` |
| `s5_third` | `['s5-b1', 's5-b2', 's5-b3', 's5-t1', 's5-t2', 's5-t3']` |
| `slideCount` | `6` |
| `slideIds` | `['s1', 's2', 's3', 's6', 's4', 's5']` |
