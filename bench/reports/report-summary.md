# 回归汇总（bench/run_all.py）

- 总耗时：158s · 步骤 25 · 失败 0

| 步骤 | 结果 | 耗时 | 摘要 |
| --- | --- | --- | --- |
| 生成 · extract/extract_reference.py | ✅ | 0.1s |  |
| 生成 · decks/build_bench_deck.py | ✅ | 0.0s |  |
| 生成 · decks/build_reference_deck.py | ✅ | 0.0s |  |
| 生成 · decks/build_steps_deck.py | ✅ | 0.0s |  |
| 生成 · decks/build_s5_deck.py | ✅ | 0.0s |  |
| 生成 · decks/build_interact_deck.py | ✅ | 0.0s |  |
| 单元测试 · cargo test | ✅ | 0.2s | test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s |
| 导出 · build/bench.hppt.json | ✅ | 0.0s |  |
| 导出 · build/reference.hppt.json | ✅ | 0.0s |  |
| 导出 · build/steps.hppt.json | ✅ | 0.0s |  |
| 导出 · build/s5.hppt.json | ✅ | 0.0s |  |
| 导出 · feature/interaction/interact.hppt.json | ✅ | 0.0s |  |
| 参考样例对照（结构/chrome/快捷键/自动播放/点击分区） | ✅ | 3.9s | 结果：26 / 26 项一致 |
| 步骤与过渡（S2） | ✅ | 0.9s | 结果：30 / 30 通过 |
| 自动播放（S3） | ✅ | 1.0s | 结果：20 / 20 通过 |
| 主题与防闪（S4） | ✅ | 2.3s | 结果：17 / 17 通过 |
| 交互控件 + 触摸 + 回退（S5） | ✅ | 2.8s | 结果：31 / 31 通过 |
| 点击顺序 + hover 效果 | ✅ | 4.3s | 结果：52 / 52 通过 |
| 逐页还原（25 页文本覆盖 + 像素差异） | ✅ | 101.6s | - 平均文本覆盖：**100.0%** |
| 预览编辑层（选中 / 拖拽 / 缩放后拖拽 / 平移） | ✅ | 0.8s |  |
| 导出留边（16:9 / 4:3 × 6 种视口） | ✅ | 12.6s | 结果：12 / 12 通过 |
| 导出目录面板滚动（25 / 60 页） | ✅ | 2.4s | 结果：16 / 16 通过 |
| chrome / 渐变与参考对齐 | ✅ | 20.0s | 结果：19 / 19 通过 |
| 目录页 goto 跳转落点 | ✅ | 2.4s | 结果：7 / 7 通过 |
| 外观方案（配色 + 样式覆盖） | ✅ | 2.8s | 结果：43 / 43 通过 |
